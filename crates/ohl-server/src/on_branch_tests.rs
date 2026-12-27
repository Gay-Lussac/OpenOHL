// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The branches over routes as OHL-Design's Routes page asks for them and
//! acts on them on a network ([`crate::on_branch`], 2026-12-24), on a
//! throwaway PostgreSQL cluster:
//!
//! - each act is decided by the rights as they are when it is asked;
//! - an approval, a submission and a merge hold for the state of the
//!   branch (and of the mains) their user looked at, for no other;
//! - nobody approves their own branch;
//! - who may review a route approves its part of every branch covering it,
//!   and no other part (question 38, 2026-12-25);
//! - a reject is one route's: the others are approved and merged, nobody
//!   merges the part rejected, and who ends the reject knows of it
//!   (2026-12-25);
//! - each act and each refusal is in the audit;
//! - nothing is answered to who sees as another user;
//! - a hidden branch is refused as one that is not there;
//! - what a member may not see of a branch is counted, never named.

use std::time::Duration;

use ohl_session::branch_page::How;
use ohl_session::rights::{HIDDEN_REFUSAL, RightsCommand, Scope, Subject};
use ohl_session::versions::{MAIN, Side};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;

use crate::client::{Joined, NetJoin, join_network};
use crate::network_tests::{add_user, local, moved, net_options};
use crate::on_branch::{
    BranchAsk, BranchPlan, BranchReply, BranchStanding, CHANGED_SINCE, PageSeen,
};
use crate::rights_tests::pump;
use crate::route_branch_tests::{ask, grant, new_branch, on_branch, rejoin, rows};
use crate::routes_tests::{admin, model, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

/// What a question or an act was answered with.
#[derive(Debug)]
pub(crate) enum Said {
    Told(BranchReply),
    Done(String),
}

/// `ask` of model `code`, answered (asked again when it came faster than a
/// user's questions are taken).
pub(crate) fn put_to(
    j: &Joined,
    next: &mut u64,
    code: &str,
    ask: BranchAsk,
) -> Result<Said, String> {
    for _ in 0..200 {
        match put_once(j, next, code, ask.clone()) {
            Err(e) if e.contains("slow down") => std::thread::sleep(Duration::from_millis(50)),
            said => return said,
        }
    }
    panic!("never taken: {ask:?}");
}

fn put_once(j: &Joined, next: &mut u64, code: &str, ask: BranchAsk) -> Result<Said, String> {
    *next += 1;
    let id = *next;
    j.link
        .send(ClientMsg::OnBranch {
            id,
            model: code.into(),
            ask,
        })
        .map_err(|e| e.to_string())?;
    let got = pump(j, &mut Vec::new(), |x| {
        matches!(x, ServerMsg::OnBranch { id: i, .. } | ServerMsg::Response { id: i, .. }
            if *i == id)
    });
    match got.last() {
        Some(ServerMsg::OnBranch { result, .. }) => result.clone().map(Said::Told),
        Some(ServerMsg::Response { result, .. }) => result.clone().map(Said::Done),
        other => Err(format!("no answer: {other:?}")),
    }
}

fn put(j: &Joined, next: &mut u64, ask: BranchAsk) -> Result<Said, String> {
    put_to(j, next, "CH", ask)
}

fn page(j: &Joined, next: &mut u64, branch: &str) -> PageSeen {
    let ask = BranchAsk::Page {
        branch: branch.into(),
        checks: false,
    };
    match put(j, next, ask) {
        Ok(Said::Told(BranchReply::Page(p))) => *p,
        other => panic!("{other:?}"),
    }
}

pub(crate) fn standing(j: &Joined, next: &mut u64, branch: &str) -> Result<BranchStanding, String> {
    let ask = BranchAsk::Standing {
        branch: branch.into(),
    };
    match put(j, next, ask)? {
        Said::Told(BranchReply::Standing(s)) => Ok(*s),
        other => panic!("{other:?}"),
    }
}

pub(crate) fn plan(
    j: &Joined,
    next: &mut u64,
    branch: &str,
    choices: ohl_session::versions::Choices,
) -> Result<BranchPlan, String> {
    let ask = BranchAsk::Plan {
        branch: branch.into(),
        routes: None,
        choices,
    };
    match put(j, next, ask)? {
        Said::Told(BranchReply::Plan(p)) => Ok(*p),
        other => panic!("{other:?}"),
    }
}

fn submit(branch: &str, seen: &str) -> BranchAsk {
    BranchAsk::Submit {
        route: None,
        branch: branch.into(),
        seen: seen.into(),
        reviewers: vec!["rita".into()],
        note: "taller towers".into(),
    }
}

fn decide(branch: &str, seen: &str, route: &str, approve: bool) -> BranchAsk {
    BranchAsk::Decide {
        over: Vec::new(),
        branch: branch.into(),
        seen: seen.into(),
        route: route.into(),
        approve,
        comment: String::new(),
    }
}

fn merge(branch: &str, seen: &str, choices: ohl_session::versions::Choices) -> BranchAsk {
    BranchAsk::Merge {
        branch: branch.into(),
        seen: seen.into(),
        routes: None,
        message: Some(format!("{branch} merged")),
        choices,
    }
}

/// The audit's rows of `user` with action `action`: target and detail.
pub(crate) fn audited(url: &str, user: &str, action: &str) -> Vec<(String, String)> {
    Network::connect(url)
        .unwrap()
        .audit_after(0, 10_000)
        .unwrap()
        .into_iter()
        .filter(|(_, a)| a[1] == user && a[2] == action)
        .map(|(_, a)| (a[3].clone(), a[4].clone()))
        .collect()
}

fn commit() -> Op {
    Op::Commit {
        message: "moved".into(),
    }
}

/// `text` names `id` as a word of its own.
fn names(text: &str, id: &str) -> bool {
    text.match_indices(id).any(|(k, _)| {
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !word(text[..k].chars().next_back()) && !word(text[k + id.len()..].chars().next())
    })
}

#[test]
fn submitted_approved_and_merged_on_a_network() {
    let Some((cluster, url)) = one_model("onbranch", 400) else {
        return;
    };
    let m = model(&url, "CH");
    let (r1, r2) = (m.routes[0].clone(), m.routes[1].clone());
    let on = |r: &str| {
        m.structures
            .iter()
            .filter(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
            .map(|(id, (_, p))| (id.clone(), *p))
            .collect::<Vec<_>>()
    };
    let (s1, p1) = on(&r1)[0].clone();
    {
        let net = Network::connect(&url).unwrap();
        // ben: the branch's maker; dan and vic: a designer and a viewer of
        // its route; rosa: its route's admin; rita: a checker, given to the
        // branch; otto, olga, mia: another route's admin and designer, a
        // library maintainer.
        add_user(&net, "ben", "designer", route_scope(&r1));
        add_user(&net, "dan", "designer", route_scope(&r1));
        add_user(&net, "vic", "viewer", route_scope(&r1));
        add_user(&net, "rosa", "route_admin", route_scope(&r1));
        add_user(&net, "rita", "viewer", route_scope(&r1));
        add_user(&net, "otto", "route_admin", route_scope(&r2));
        add_user(&net, "olga", "designer", route_scope(&r2));
        add_user(
            &net,
            "mia",
            "library_maintainer",
            Scope {
                library_kind: Some("cables".into()),
                ..Scope::default()
            },
        );
    }
    admin(
        &url,
        "admin",
        RightsCommand::SetRoute {
            route: r1.clone(),
            owner_group: None,
            built: None,
            protected: Some(true),
        },
    )
    .unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let ben = rejoin(&server, "ben");
    ask(&ben, &mut n, MAIN, new_branch("work", &[&r1])).unwrap();
    let shift = |n: &mut u64, dx: f64| {
        let to = [p1[0] + dx, p1[1], p1[2]];
        ask(&ben, n, "work", moved(&s1, to)).unwrap();
    };
    shift(&mut n, 0.5);
    ask(&ben, &mut n, "work", commit()).unwrap();
    grant(&url, "admin", "rita", "checker", on_branch("work", &r1)).unwrap();
    let main = rows(&url, MAIN);
    let unchanged = |what: &str| assert_eq!(rows(&url, MAIN), main, "{what}");
    let every = |branch: &str, seen: &str| {
        [
            BranchAsk::Page {
                branch: branch.into(),
                checks: true,
            },
            BranchAsk::Standing {
                branch: branch.into(),
            },
            BranchAsk::Plan {
                branch: branch.into(),
                routes: None,
                choices: Default::default(),
            },
            submit(branch, seen),
            decide(branch, seen, &r1, true),
            merge(branch, seen, Default::default()),
        ]
    };

    // Who may not see the branch: refused as one that is not there, each
    // time in the audit.
    let at = page(&ben, &mut n, "work").seen;
    for who in ["otto", "olga", "mia"] {
        let j = rejoin(&server, who);
        for (code, branch) in [("CH", "work"), ("CH", "not there"), ("XX", "work")] {
            for q in every(branch, &at) {
                let e = put_to(&j, &mut n, code, q.clone()).unwrap_err();
                // (A line one sees nothing of, or that is not there.)
                let hidden = if code == "CH" {
                    HIDDEN_REFUSAL.to_owned()
                } else {
                    crate::network::no_line()
                };
                assert_eq!(e, hidden, "{who}: {q:?}");
            }
        }
        assert_eq!(audited(&url, who, "refused").len(), 18, "{who}");
    }
    unchanged("asked for by who may not see it");

    // Who sees it and does not work on it reads it, and does nothing.
    let rita = rejoin(&server, "rita");
    let rosa = rejoin(&server, "rosa");
    for who in ["dan", "vic"] {
        let j = rejoin(&server, who);
        assert_eq!(page(&j, &mut n, "work").seen, at);
        let s = standing(&j, &mut n, "work").unwrap();
        assert!(s.submit.as_deref().unwrap().contains("may not submit"));
        assert!(s.merge.as_deref().unwrap().contains("may not merge"));
        assert!(s.decides(&r1).unwrap().contains("needs review"));
        for q in every("work", &at).into_iter().skip(2) {
            let e = put(&j, &mut n, q.clone()).unwrap_err();
            assert!(
                e.contains("may not") || e.contains("needs review"),
                "{who}: {q:?}: {e}"
            );
        }
        // (The three acts: asking what a merge would change is none.)
        assert_eq!(audited(&url, who, "refused").len(), 3, "{who}");
    }

    // Submitted by its maker, for the state they looked at.
    let s = standing(&ben, &mut n, "work").unwrap();
    assert_eq!((s.submit.as_deref(), s.uncommitted), (None, false));
    assert!(s.review.is_none());
    let before = standing(&rosa, &mut n, "work").unwrap();
    assert!(before.decides(&r1).unwrap().contains("not submitted"));
    assert_eq!(
        put(&ben, &mut n, submit("work", "0123")).unwrap_err(),
        CHANGED_SINCE
    );
    for (who, why) in [
        ("nobody", "not a user of this network"),
        ("ben", "another user reviews it"),
    ] {
        let mut ask = submit("work", &s.seen);
        if let BranchAsk::Submit { reviewers, .. } = &mut ask {
            *reviewers = vec![who.into()];
        }
        let e = put(&ben, &mut n, ask).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    put(&ben, &mut n, submit("work", &s.seen)).unwrap();
    let e = put(&ben, &mut n, submit("work", &s.seen)).unwrap_err();
    assert!(e.contains("submitted for review already"), "{e}");
    let s = standing(&ben, &mut n, "work").unwrap();
    assert_eq!(s.review.unwrap().reviewers, ["rita"]);
    // Its reviewers are told to who works on it or decides, not to a
    // viewer (counted).
    let vic = rejoin(&server, "vic");
    let v = standing(&vic, &mut n, "work").unwrap().review.unwrap();
    assert_eq!((v.reviewers.len(), v.hidden), (0, 1));
    drop(vic);

    // An approval holds for what its user looked at, for nothing else:
    // changed since, refused with that reason, never carried over.
    let looked = page(&rita, &mut n, "work").seen;
    shift(&mut n, 0.6);
    let e = put(&rita, &mut n, decide("work", &looked, &r1, true)).unwrap_err();
    assert!(e.contains("not committed"), "{e}");
    // (Looked at with work not committed: not approved either.)
    let open = page(&rita, &mut n, "work").seen;
    assert_ne!(open, looked);
    let e = put(&rita, &mut n, decide("work", &open, &r1, true)).unwrap_err();
    assert!(e.contains("not committed"), "{e}");
    ask(&ben, &mut n, "work", commit()).unwrap();
    for old in [&looked, &open] {
        let e = put(&rita, &mut n, decide("work", old, &r1, true)).unwrap_err();
        assert_eq!(e, CHANGED_SINCE);
    }
    let approved = |n: &mut u64| {
        let s = standing(&ben, n, "work").unwrap();
        let r = s.members.routes.iter().find(|r| r.route == r1).unwrap();
        r.approval.approved.clone()
    };
    assert!(approved(&mut n).is_empty());
    // A decision not bound to a state is not taken.
    let e = ask(
        &rita,
        &mut n,
        MAIN,
        Op::DecideRouteApproval {
            name: "work".into(),
            route: None,
            approve: true,
            comment: "not bound".into(),
            right: None,
        },
    )
    .unwrap_err();
    assert!(!e.is_empty() && approved(&mut n).is_empty(), "{e}");
    let looked = page(&rita, &mut n, "work").seen;
    // Nobody approves their own branch.
    let e = put(&ben, &mut n, decide("work", &looked, &r1, true)).unwrap_err();
    assert!(e.contains("another user approves"), "{e}");
    // Not on a route it did not change (or that is not there).
    let e = put(&rita, &mut n, decide("work", &looked, &r2, true)).unwrap_err();
    assert_eq!(e, HIDDEN_REFUSAL);
    put(&rita, &mut n, decide("work", &looked, &r1, false)).unwrap();
    assert!(approved(&mut n).is_empty());
    // Rejected: the review stays open; the whole review rejected is
    // submitted again before it is decided on.
    let s = standing(&ben, &mut n, "work").unwrap();
    assert!(s.review.is_some() && s.reject.unwrap().contains("made it"));
    assert_eq!(s.again, [(r1.clone(), None)]);
    let reject = |seen: &str| BranchAsk::Reject {
        branch: "work".into(),
        seen: seen.into(),
        comment: "not so".into(),
    };
    assert!(put(&ben, &mut n, reject(&looked)).is_err());
    assert_eq!(
        put(&rita, &mut n, reject("0123")).unwrap_err(),
        CHANGED_SINCE
    );
    put(&rita, &mut n, reject(&looked)).unwrap();
    let e = put(&rita, &mut n, decide("work", &looked, &r1, true)).unwrap_err();
    assert!(e.contains("not submitted for review"), "{e}");
    assert_eq!(standing(&ben, &mut n, "work").unwrap().submit, None);
    put(&ben, &mut n, submit("work", &looked)).unwrap();
    put(&rita, &mut n, decide("work", &looked, &r1, true)).unwrap();
    assert_eq!(approved(&mut n), ["rita"]);
    // Committed on since: it lapses, and the merge waits again.
    shift(&mut n, 0.7);
    ask(&ben, &mut n, "work", commit()).unwrap();
    assert!(approved(&mut n).is_empty());
    let p = plan(&ben, &mut n, "work", Default::default()).unwrap();
    assert!(
        p.refusal
            .as_deref()
            .unwrap()
            .contains("waiting for an approval"),
        "{p:?}"
    );
    assert!(put(&ben, &mut n, merge("work", &p.seen, Default::default())).is_err());
    unchanged("merged without an approval");
    let looked = page(&rita, &mut n, "work").seen;
    put(&rita, &mut n, decide("work", &looked, &r1, true)).unwrap();
    let p = plan(&ben, &mut n, "work", Default::default()).unwrap();
    assert_eq!(p.refusal, None);

    // The rights as they are when it is asked, not as when the page was
    // read: rita is no more a checker of the branch.
    let id = Network::connect(&url)
        .unwrap()
        .rights()
        .unwrap()
        .assignments
        .iter()
        .find(|a| {
            a.subject == Subject::User("rita".into()) && a.scope.branch.as_deref() == Some("work")
        })
        .unwrap()
        .id;
    admin(&url, "admin", RightsCommand::Unassign { id }).unwrap();
    let mut said = put(&rita, &mut n, decide("work", &looked, &r1, false));
    if said.as_ref().is_err_and(|e| e.contains("not joined")) {
        // (Let go with the change: joining again gives nothing back.)
        drop(rita);
        let rita = rejoin(&server, "rita");
        said = put(&rita, &mut n, decide("work", &looked, &r1, false));
    }
    let e = said.unwrap_err();
    assert!(e.contains("needs review"), "{e}");
    // Nor does their approval count any more.
    let e = put(&ben, &mut n, merge("work", &p.seen, Default::default())).unwrap_err();
    assert!(e.contains("approv"), "{e}");
    unchanged("merged on an approval no more allowed");
    put(&rosa, &mut n, decide("work", &looked, &r1, true)).unwrap();

    // A merge holds for the mains it was worked out over: rosa moves the
    // same tower on main.
    let p = plan(&ben, &mut n, "work", Default::default()).unwrap();
    assert_eq!((p.refusal.as_deref(), p.conflicts.len()), (None, 0));
    assert_eq!(p.routes, std::slice::from_ref(&r1));
    assert!(p.changes.objects.iter().any(|o| o.id == s1));
    ask(&rosa, &mut n, MAIN, moved(&s1, [p1[0], p1[1] + 0.3, p1[2]])).unwrap();
    let e = plan(&ben, &mut n, "work", Default::default())
        .unwrap()
        .refusal
        .unwrap();
    assert!(e.contains("no commit records"), "{e}");
    ask(&rosa, &mut n, MAIN, commit()).unwrap();
    let now = rows(&url, MAIN);
    let e = put(&ben, &mut n, merge("work", &p.seen, Default::default())).unwrap_err();
    assert_eq!(e, CHANGED_SINCE);
    // Both changed it: settled first.
    let p = plan(&ben, &mut n, "work", Default::default()).unwrap();
    assert!(!p.conflicts.is_empty() && p.conflicts.iter().all(|c| c.chosen.is_none()));
    assert!(put(&ben, &mut n, merge("work", &p.seen, Default::default())).is_err());
    assert_eq!(rows(&url, MAIN), now, "merged with a conflict");
    let choices: ohl_session::versions::Choices = p
        .conflicts
        .iter()
        .map(|c| (c.key.clone(), Side::Theirs))
        .collect();
    let p = plan(&ben, &mut n, "work", choices.clone()).unwrap();
    assert!(p.conflicts.iter().all(|c| c.chosen == Some(Side::Theirs)));
    let done = put(&ben, &mut n, merge("work", &p.seen, choices)).unwrap();
    assert!(
        matches!(&done, Said::Done(t) if t.contains("work")),
        "{done:?}"
    );
    let t: serde_json::Value =
        serde_json::from_str(&rows(&url, MAIN)[&("structure".to_owned(), s1.clone())]).unwrap();
    assert!((t["position"][0].as_f64().unwrap() - (p1[0] + 0.7)).abs() < 1e-9);
    // Merged: nothing more is done on it.
    for q in every("work", &p.seen).into_iter().skip(3) {
        assert!(put(&ben, &mut n, q).is_err());
    }
    // What is too long is refused.
    let e = put(&ben, &mut n, submit("work", &"x".repeat(300))).unwrap_err();
    assert!(e.contains("too long"), "{e}");

    // Each act and each refusal is in the audit.
    let acts = |who: &str| -> String {
        audited(&url, who, "route_branch")
            .into_iter()
            .map(|(_, d)| d + "\n")
            .collect()
    };
    assert!(acts("ben").contains("submitted"), "{}", acts("ben"));
    assert!(acts("ben").contains("merged"), "{}", acts("ben"));
    assert!(acts("rita").contains("approved") && acts("rita").contains("rejected"));
    assert!(acts("rosa").contains("approved"));
    let refused = audited(&url, "rita", "refused");
    // (Four on a state not as it is, the unbound one, another route, the
    // right taken away.)
    assert!(refused.len() >= 7, "{refused:?}");
    assert!(refused.iter().any(|(_, why)| why.contains("changed since")));
    assert!(
        refused
            .iter()
            .any(|(what, _)| what.contains("CH/work") && what.contains("approve")),
        "{refused:?}"
    );

    // Seeing as another user: nothing is answered, nothing is done.
    ask(&ben, &mut n, MAIN, new_branch("next", &[&r1])).unwrap();
    ask(&ben, &mut n, "next", moved(&s1, p1)).unwrap();
    ask(&ben, &mut n, "next", commit()).unwrap();
    let at = page(&ben, &mut n, "next").seen;
    let main = rows(&url, MAIN);
    let seeing = loop {
        let how = NetJoin {
            see_as: Some("ben".into()),
            ..NetJoin::default()
        };
        match join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}) {
            Ok(j) => break j,
            Err(e) => assert!(e.contains("connected already"), "{e}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let had = audited(&url, "admin", "refused").len();
    for q in every("next", &at) {
        let e = put(&seeing, &mut n, q).unwrap_err();
        assert!(e.contains("seeing as another user"), "{e}");
    }
    assert_eq!(audited(&url, "admin", "refused").len(), had + 6);
    assert_eq!(rows(&url, MAIN), main);
    assert!(standing(&ben, &mut n, "next").unwrap().review.is_none());
    drop((seeing, ben, rosa));
    server.stop();
    drop(cluster);
}

#[test]
fn what_a_member_may_not_see_is_counted_never_named() {
    let Some((cluster, url)) = one_model("onbhide", 400) else {
        return;
    };
    let m = model(&url, "CH");
    let (r1, r2) = (m.routes[0].clone(), m.routes[1].clone());
    let only = |r: &str| {
        m.structures
            .iter()
            .find(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
            .map(|(id, (_, p))| (id.clone(), *p))
            .unwrap()
    };
    let (s1, p1) = only(&r1);
    let (s2, p2) = only(&r2);
    {
        let net = Network::connect(&url).unwrap();
        // eva: designer of both routes; ben: of route 1, a member of the
        // branch on it.
        add_user(&net, "eva", "designer", route_scope(&r1));
        add_user(&net, "ben", "designer", route_scope(&r1));
    }
    grant(&url, "admin", "eva", "designer", route_scope(&r2)).unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let eva = rejoin(&server, "eva");
    ask(&eva, &mut n, MAIN, new_branch("wide", &[&r1, &r2])).unwrap();
    for (s, p) in [(&s1, p1), (&s2, p2)] {
        ask(&eva, &mut n, "wide", moved(s, [p[0] + 0.5, p[1], p[2]])).unwrap();
    }
    ask(&eva, &mut n, "wide", commit()).unwrap();
    grant(&url, "eva", "ben", "designer", on_branch("wide", &r1)).unwrap();
    let ben = rejoin(&server, "ben");
    // Both changed on main too: a conflict on each.
    for (s, p) in [(&s1, p1), (&s2, p2)] {
        ask(&eva, &mut n, MAIN, moved(s, [p[0], p[1] + 0.4, p[2]])).unwrap();
    }
    ask(&eva, &mut n, MAIN, commit()).unwrap();
    let whole = plan(&eva, &mut n, "wide", Default::default()).unwrap();
    let on = |id: &str| {
        whole
            .conflicts
            .iter()
            .filter(|c| c.split_key().0 == format!("structure:{id}"))
            .count()
    };
    assert!(on(&s1) > 0 && on(&s2) > 0, "{whole:?}");
    assert_eq!((whole.hidden, whole.hidden_routes), (0, 0));
    let main = rows(&url, MAIN);
    let mine = plan(&ben, &mut n, "wide", Default::default()).unwrap();
    assert_eq!(mine.routes, std::slice::from_ref(&r1));
    assert_eq!(mine.hidden_routes, 1);
    // Their own conflicts, as who sees all is told them; the others not.
    assert!(mine.conflicts.iter().all(|c| whole.conflicts.contains(c)));
    assert!(mine.conflicts.len() < whole.conflicts.len(), "{mine:?}");
    assert!(
        mine.conflicts
            .iter()
            .any(|c| c.split_key().0 == format!("structure:{s1}"))
    );
    assert!(mine.refusal.is_some());
    let at = standing(&ben, &mut n, "wide").unwrap();
    let choices: ohl_session::versions::Choices = mine
        .conflicts
        .iter()
        .map(|c| (c.key.clone(), Side::Theirs))
        .collect();
    let settled = plan(&ben, &mut n, "wide", choices.clone()).unwrap();
    assert!(
        settled.hidden > 0 || settled.refusal.is_some(),
        "{settled:?}"
    );
    let e = put(&ben, &mut n, merge("wide", &settled.seen, choices)).unwrap_err();
    for text in [
        serde_json::to_string(&mine).unwrap(),
        serde_json::to_string(&settled).unwrap(),
        serde_json::to_string(&at).unwrap(),
        serde_json::to_string(&page(&ben, &mut n, "wide")).unwrap(),
        e,
    ] {
        assert!(!names(&text, &s2) && !names(&text, &r2), "{text}");
    }
    assert_eq!(rows(&url, MAIN), main);
    drop((ben, eva));
    server.stop();
    drop(cluster);
}

/// An alignment of each of `routes` alone, with its first point.
fn alignments(url: &str, routes: &[&String]) -> Vec<(String, [f64; 3])> {
    let net = Network::connect(url).unwrap();
    let mut s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
    let line = s.line().clone();
    let keys: Vec<(Kind, String)> = line
        .alignments
        .iter()
        .map(|a| (Kind::Alignment, a.id.clone()))
        .collect();
    let on = s.object_routes(&keys);
    let of = |r: &str| {
        let k = on
            .iter()
            .position(|x| x.len() == 1 && x.contains(r))
            .unwrap();
        let first = line.alignment_point(&line.alignments[k].points[0]);
        (keys[k].1.clone(), first.unwrap().position)
    };
    routes.iter().map(|r| of(r)).collect()
}

/// The numbers of `who`'s assignments.
fn held(url: &str, who: &str) -> Vec<i64> {
    let net = Network::connect(url).unwrap();
    let r = net.rights().unwrap();
    r.assignments
        .iter()
        .filter(|a| a.subject == Subject::User(who.into()))
        .map(|a| a.id)
        .collect()
}

/// Question 38 (2026-12-25): a checker of a route, with no right on the
/// branch.
#[test]
fn a_checker_of_a_route_approves_its_part_of_every_branch() {
    let Some((cluster, url)) = one_model("onbroute", 400) else {
        return;
    };
    let m = model(&url, "CH");
    let (r1, r2) = (m.routes[0].clone(), m.routes[1].clone());
    let only = |r: &str| {
        m.structures
            .iter()
            .find(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
            .map(|(id, (_, p))| (id.clone(), *p))
            .unwrap()
    };
    let towers = [only(&r1), only(&r2)];
    {
        let net = Network::connect(&url).unwrap();
        // eva: designer of both routes; cara: checker of route 1.
        add_user(&net, "eva", "designer", route_scope(&r1));
        add_user(&net, "cara", "checker", route_scope(&r1));
        add_user(&net, "rita", "viewer", route_scope(&r1));
    }
    grant(&url, "admin", "eva", "designer", route_scope(&r2)).unwrap();
    for r in [&r1, &r2] {
        admin(
            &url,
            "admin",
            RightsCommand::SetRoute {
                route: r.clone(),
                owner_group: None,
                built: None,
                protected: Some(true),
            },
        )
        .unwrap();
    }
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let eva = rejoin(&server, "eva");
    ask(&eva, &mut n, MAIN, new_branch("wide", &[&r1, &r2])).unwrap();
    let shift = |n: &mut u64, dx: f64| {
        for (s, p) in &towers {
            ask(&eva, n, "wide", moved(s, [p[0] + dx, p[1], p[2]])).unwrap();
        }
        ask(&eva, n, "wide", commit()).unwrap();
    };
    // (A point added to an alignment of each route, too: main has no place
    // for an object a branch added.)
    for (route, p) in alignments(&url, &[&r1, &r2]) {
        let command = Command::InsertAlignmentPoint {
            route,
            index: 0,
            position: [p[0] - 40.0, p[1] - 40.0, p[2]],
            point: None,
        };
        ask(&eva, &mut n, "wide", Op::Do { command }).unwrap();
    }
    shift(&mut n, 0.5);
    let whole = page(&eva, &mut n, "wide");
    let added = |p: &PageSeen, r: &String| -> Vec<String> {
        let rows = p.page.objects.iter();
        rows.filter(|o| o.how == How::Added && o.routes.contains(r))
            .map(|o| o.id.clone())
            .collect()
    };
    let (new1, new2) = (added(&whole, &r1), added(&whole, &r2));
    assert_eq!((new1.len(), new2.len()), (1, 1), "{:?}", whole.page);
    let seen = whole.seen;
    put(&eva, &mut n, submit("wide", &seen)).unwrap();

    // cara sees their route's part; the other's counted, never named.
    let mut cara = rejoin(&server, "cara");
    let p = page(&cara, &mut n, "wide");
    let s = standing(&cara, &mut n, "wide").unwrap();
    assert!(p.page.objects.iter().any(|o| o.id == towers[0].0));
    assert_eq!(added(&p, &r1), new1, "what was added on their route, too");
    assert!(p.page.hidden > 0, "{:?}", p.page);
    for text in [
        serde_json::to_string(&p).unwrap(),
        serde_json::to_string(&s).unwrap(),
    ] {
        for hidden in [&towers[1].0, &r2, &new2[0]] {
            assert!(!names(&text, hidden), "{hidden}: {text}");
        }
    }
    assert_eq!(s.decides(&r1), None);
    assert!(s.submit.is_some() && s.merge.is_some(), "nothing but that");
    // Their own part, and no other: hidden, and once they see that route.
    let e = put(&cara, &mut n, decide("wide", &p.seen, &r2, true)).unwrap_err();
    assert_eq!(e, HIDDEN_REFUSAL);
    put(&cara, &mut n, decide("wide", &p.seen, &r1, true)).unwrap();
    let approved = |n: &mut u64, route: &str| {
        let s = standing(&eva, n, "wide").unwrap();
        let r = s.members.routes.iter().find(|r| r.route == route).unwrap();
        r.approval.approved.clone()
    };
    assert_eq!(approved(&mut n, &r1), ["cara"]);
    assert!(approved(&mut n, &r2).is_empty());
    grant(&url, "admin", "cara", "viewer", route_scope(&r2)).unwrap();
    drop(cara);
    cara = rejoin(&server, "cara");
    let e = put(&cara, &mut n, decide("wide", &p.seen, &r2, true)).unwrap_err();
    assert!(e.contains("needs review on the route"), "{e}");
    // The audit names the right it came from.
    let by = held(&url, "cara")[0];
    let acts = audited(&url, "cara", "route_branch");
    assert!(
        acts.iter().any(|(_, d)| d.contains(&format!(
            "approved on route {r1} by right #{by} on the route"
        ))),
        "{acts:?}"
    );
    // Merging still waits for the other route.
    let main = rows(&url, MAIN);
    let q = plan(&eva, &mut n, "wide", Default::default()).unwrap();
    let why = q.refusal.unwrap();
    assert!(names(&why, &r2) && !names(&why, &r1), "{why}");
    assert!(put(&eva, &mut n, merge("wide", &q.seen, Default::default())).is_err());

    // Changed since: refused for what was seen, and the approval lapses.
    shift(&mut n, 0.6);
    let e = put(&cara, &mut n, decide("wide", &p.seen, &r1, true)).unwrap_err();
    assert_eq!(e, CHANGED_SINCE);
    assert!(approved(&mut n, &r1).is_empty());
    let p = page(&cara, &mut n, "wide");
    put(&cara, &mut n, decide("wide", &p.seen, &r1, true)).unwrap();

    // Never on a branch they made themselves, whatever they hold there.
    grant(&url, "admin", "cara", "designer", route_scope(&r1)).unwrap();
    drop(cara);
    cara = rejoin(&server, "cara");
    ask(&cara, &mut n, MAIN, new_branch("own", &[&r1])).unwrap();
    let (s1, p1) = &towers[0];
    ask(&cara, &mut n, "own", moved(s1, [p1[0], p1[1] + 0.2, p1[2]])).unwrap();
    ask(&cara, &mut n, "own", commit()).unwrap();
    let own = page(&cara, &mut n, "own").seen;
    put(&cara, &mut n, submit("own", &own)).unwrap();
    let e = put(&cara, &mut n, decide("own", &own, &r1, true)).unwrap_err();
    assert!(e.contains("another user approves"), "{e}");

    // The right taken away after the page was read: refused at the act,
    // and the approval given by it counts no more.
    admin(&url, "admin", RightsCommand::Unassign { id: by }).unwrap();
    drop(cara);
    cara = rejoin(&server, "cara");
    let e = put(&cara, &mut n, decide("wide", &p.seen, &r1, false)).unwrap_err();
    assert!(e.contains("needs review on the route"), "{e}");
    let q = plan(&eva, &mut n, "wide", Default::default()).unwrap();
    assert!(names(&q.refusal.unwrap(), &r1));
    let refused = audited(&url, "cara", "refused");
    assert!(refused.len() >= 5, "{refused:?}");
    assert_eq!(rows(&url, MAIN), main);
    drop((cara, eva));
    server.stop();
    drop(cluster);
}

/// Rejects per route (2026-12-25): one route rejected while another is
/// approved and merged; the part changed, submitted again alone, approved;
/// a program that knows the review's one state only.
#[test]
fn a_reject_is_one_routes_and_the_others_are_merged() {
    let Some((cluster, url)) = one_model("onbreject", 400) else {
        return;
    };
    let m = model(&url, "CH");
    let (r1, r2) = (m.routes[0].clone(), m.routes[1].clone());
    let only = |r: &str| {
        m.structures
            .iter()
            .find(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
            .map(|(id, (_, p))| (id.clone(), *p))
            .unwrap()
    };
    let towers = [only(&r1), only(&r2)];
    {
        let net = Network::connect(&url).unwrap();
        // eva: designer of both routes; cara and carl: checkers of one
        // each; chris: of both; ben: a member of the branch on route 1.
        add_user(&net, "eva", "designer", route_scope(&r1));
        add_user(&net, "cara", "checker", route_scope(&r1));
        add_user(&net, "carl", "checker", route_scope(&r2));
        add_user(&net, "chris", "checker", route_scope(&r1));
        add_user(&net, "ben", "designer", route_scope(&r1));
    }
    grant(&url, "admin", "eva", "designer", route_scope(&r2)).unwrap();
    grant(&url, "admin", "chris", "checker", route_scope(&r2)).unwrap();
    // (Route 2 needs no approval: rejected, it is held all the same.)
    admin(
        &url,
        "admin",
        RightsCommand::SetRoute {
            route: r1.clone(),
            owner_group: None,
            built: None,
            protected: Some(true),
        },
    )
    .unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let eva = rejoin(&server, "eva");
    ask(&eva, &mut n, MAIN, new_branch("wide", &[&r1, &r2])).unwrap();
    for (s, p) in &towers {
        ask(&eva, &mut n, "wide", moved(s, [p[0] + 0.5, p[1], p[2]])).unwrap();
    }
    ask(&eva, &mut n, "wide", commit()).unwrap();
    grant(&url, "eva", "ben", "designer", on_branch("wide", &r1)).unwrap();
    let (cara, carl, chris, ben) = (
        rejoin(&server, "cara"),
        rejoin(&server, "carl"),
        rejoin(&server, "chris"),
        rejoin(&server, "ben"),
    );
    let seen = page(&eva, &mut n, "wide").seen;
    let again = |seen: &str, route: &str| BranchAsk::Submit {
        branch: "wide".into(),
        seen: seen.into(),
        reviewers: Vec::new(),
        note: "nearer now".into(),
        route: Some(route.into()),
    };
    let reject = |seen: &str| BranchAsk::Reject {
        branch: "wide".into(),
        seen: seen.into(),
        comment: String::new(),
    };
    let e = put(&eva, &mut n, again(&seen, &r2)).unwrap_err();
    assert!(e.contains("submit the branch"), "{e}");
    let mut whole = submit("wide", &seen);
    if let BranchAsk::Submit { reviewers, .. } = &mut whole {
        reviewers.clear();
    }
    put(&eva, &mut n, whole).unwrap();
    let e = put(&eva, &mut n, again(&seen, &r2)).unwrap_err();
    assert!(e.contains("nobody decided on it yet"), "{e}");

    // carl rejects route 2, cara approves route 1: the review stays open.
    put(&carl, &mut n, decide("wide", &seen, &r2, false)).unwrap();
    put(&cara, &mut n, decide("wide", &seen, &r1, true)).unwrap();
    let part = |j: &Joined, n: &mut u64, route: &str| {
        let s = standing(j, n, "wide").unwrap();
        let r = s.members.routes.iter().find(|r| r.route == route);
        (s.review.is_some(), r.unwrap().approval.clone())
    };
    let (open, a) = part(&eva, &mut n, &r2);
    assert!(open && a.rejected == ["carl"] && a.waits(), "{a:?}");
    // What a program of before reads of it: needed, rejected, waiting.
    assert!(a.needed && a.approved.is_empty());
    assert_eq!(part(&eva, &mut n, &r1).1.approved, ["cara"]);
    let row = |j: &Joined, n: &mut u64| {
        *n += 1;
        j.link
            .send(ClientMsg::RouteBranches { model: "CH".into() })
            .unwrap();
        let got = pump(j, &mut Vec::new(), |x| {
            matches!(x, ServerMsg::RouteBranches { .. })
        });
        let Some(ServerMsg::RouteBranches { result, .. }) = got.last() else {
            panic!("{got:?}");
        };
        let rows = result.as_ref().unwrap();
        rows.iter().find(|b| b.name == "wide").unwrap().clone()
    };
    let b = row(&eva, &mut n);
    assert_eq!(
        (&b.waiting, &b.rejected),
        (&vec![r2.clone()], &vec![r2.clone()])
    );

    // Nobody merges the rejected part: whole, alone, by the page's act, by
    // an edit as a program of before sends it, or by the review's number.
    let main = rows(&url, MAIN);
    let q = plan(&eva, &mut n, "wide", Default::default()).unwrap();
    let why = q.refusal.unwrap();
    assert!(names(&why, &r2) && !names(&why, &r1), "{why}");
    let e = put(&eva, &mut n, merge("wide", &q.seen, Default::default())).unwrap_err();
    assert!(e.contains("rejected on") && names(&e, &r2), "{e}");
    let network_admin = rejoin(&server, "admin");
    let id = standing(&eva, &mut n, "wide").unwrap().review.unwrap().id;
    for j in [&eva, &network_admin] {
        for op in [
            Op::MergeRouteBranch {
                name: "wide".into(),
                routes: None,
                message: None,
                choices: Default::default(),
            },
            Op::DecideReview {
                id,
                approve: true,
                comment: String::new(),
            },
            Op::MergeReview {
                id,
                message: None,
                choices: Default::default(),
            },
        ] {
            assert!(ask(j, &mut n, MAIN, op.clone()).is_err(), "{op:?}");
        }
    }
    // ben sees route 1 only: held by a route not named, nor its rejecter.
    let q = plan(&ben, &mut n, "wide", Default::default()).unwrap();
    let s = standing(&ben, &mut n, "wide").unwrap();
    let raw = Op::MergeRouteBranch {
        name: "wide".into(),
        routes: None,
        message: None,
        choices: Default::default(),
    };
    let e = ask(&ben, &mut n, MAIN, raw).unwrap_err();
    // (Who did something on the branch is in its acts, not on what.)
    assert!(!names(&serde_json::to_string(&s).unwrap(), &r2), "{s:?}");
    for text in [
        serde_json::to_string(&q).unwrap(),
        serde_json::to_string(&row(&ben, &mut n)).unwrap(),
        e,
    ] {
        assert!(!names(&text, &r2) && !names(&text, "carl"), "{text}");
    }
    assert!(q.refusal.unwrap().contains("a route you may not see"));
    let e = put(&ben, &mut n, again(&seen, &r2)).unwrap_err();
    assert_eq!(e, HIDDEN_REFUSAL);
    assert_eq!(rows(&url, MAIN), main);

    // The other route is merged alone; the rejected one stays, rejected.
    let group = Some(vec![r1.clone()]);
    let p = BranchAsk::Plan {
        branch: "wide".into(),
        routes: group.clone(),
        choices: Default::default(),
    };
    let Said::Told(BranchReply::Plan(q)) = put(&eva, &mut n, p).unwrap() else {
        panic!();
    };
    assert_eq!(q.refusal, None);
    let mut one = merge("wide", &q.seen, Default::default());
    if let BranchAsk::Merge { routes, .. } = &mut one {
        *routes = group;
    }
    put(&eva, &mut n, one).unwrap();
    assert_ne!(rows(&url, MAIN), main);
    assert_eq!(part(&eva, &mut n, &r2).1.rejected, ["carl"]);

    // Another checker of the route ends the reject knowing of it only: a
    // program of before does not say so.
    let seen = page(&chris, &mut n, "wide").seen;
    let e = put(&chris, &mut n, decide("wide", &seen, &r2, true)).unwrap_err();
    assert!(names(&e, "carl"), "{e}");
    let over = |who: &str| BranchAsk::Decide {
        branch: "wide".into(),
        seen: seen.clone(),
        route: r2.clone(),
        approve: true,
        comment: String::new(),
        over: vec![who.into()],
    };
    assert!(put(&chris, &mut n, over("cara")).is_err());
    put(&chris, &mut n, over("carl")).unwrap();
    let a = part(&eva, &mut n, &r2).1;
    assert_eq!(
        (&a.approved[..], &a.rejected[..]),
        (&["chris".to_owned()][..], &[][..])
    );
    assert_eq!(a.rejected_before, ["carl"]);
    put(&carl, &mut n, decide("wide", &seen, &r2, false)).unwrap();

    // The part changed: no longer rejected; submitted again alone (by who
    // works on it, not twice), approved, merged.
    let (s2, p2) = &towers[1];
    ask(&eva, &mut n, "wide", moved(s2, [p2[0] + 0.2, p2[1], p2[2]])).unwrap();
    ask(&eva, &mut n, "wide", commit()).unwrap();
    let a = part(&eva, &mut n, &r2).1;
    assert!(a.rejected.is_empty() && a.lapsed.contains(&"carl".to_owned()));
    let seen = page(&carl, &mut n, "wide").seen;
    assert!(put(&carl, &mut n, again(&seen, &r2)).is_err());
    put(&eva, &mut n, again(&seen, &r2)).unwrap();
    let a = part(&carl, &mut n, &r2).1;
    assert_eq!(a.again.unwrap().note, "nearer now");
    assert!(put(&eva, &mut n, again(&seen, &r2)).is_err());
    put(&carl, &mut n, decide("wide", &seen, &r2, true)).unwrap();
    let q = plan(&eva, &mut n, "wide", Default::default()).unwrap();
    assert_eq!(q.refusal, None);
    put(&eva, &mut n, merge("wide", &q.seen, Default::default())).unwrap();

    // The whole review is rejected by who may approve every route of it.
    ask(&eva, &mut n, MAIN, new_branch("wide 2", &[&r1, &r2])).unwrap();
    for (s, p) in &towers {
        ask(&eva, &mut n, "wide 2", moved(s, [p[0], p[1] + 0.3, p[2]])).unwrap();
    }
    ask(&eva, &mut n, "wide 2", commit()).unwrap();
    let seen = page(&eva, &mut n, "wide 2").seen;
    let mut whole = submit("wide 2", &seen);
    if let BranchAsk::Submit { reviewers, .. } = &mut whole {
        reviewers.clear();
    }
    put(&eva, &mut n, whole).unwrap();
    let mut no = reject(&seen);
    if let BranchAsk::Reject { branch, .. } = &mut no {
        *branch = "wide 2".into();
    }
    let e = put(&cara, &mut n, no.clone()).unwrap_err();
    assert!(e.contains("not told to you") && !names(&e, &r2), "{e}");
    assert_eq!(standing(&chris, &mut n, "wide 2").unwrap().reject, None);
    put(&chris, &mut n, no).unwrap();
    let s = standing(&eva, &mut n, "wide 2").unwrap();
    assert!(s.review.is_none() && s.submit.is_none());
    assert!(
        s.members
            .routes
            .iter()
            .all(|r| r.approval.rejected == ["chris"])
    );
    let acts = audited(&url, "chris", "route_branch");
    assert!(
        acts.iter().any(|(_, d)| d.contains("the whole review")),
        "{acts:?}"
    );
    drop((eva, cara, carl, chris, ben, network_admin));
    server.stop();
    drop(cluster);
}
