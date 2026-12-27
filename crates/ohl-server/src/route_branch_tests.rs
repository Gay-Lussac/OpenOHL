// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Branches over routes on a network's server (O17, *Versions per route*,
//! R5), on a throwaway PostgreSQL cluster: the nine operations R2's
//! question 28 refused there and R4's submission and approvals, decided by
//! the network's one function on a branch (R4) — made by who may edit its
//! routes, worked on by its maker, its members (grants on it, given by
//! `ohl network rights`) and its routes' admins, merged by who works on it
//! with each built or protected route's part approved by somebody else;
//! route tags by who edits the route, snapshots by network admins; every
//! act audited. A property: over random commands, branches, grants,
//! approvals and merges by random users, no object of a line changes
//! outside the rights of whoever asked (main: as on main; a branch: on
//! that branch only).

use std::collections::{BTreeMap, BTreeSet};

use ohl_session::rights::{BranchRef, NoModels, Permission, Placement, Scope, Subject, Target};
use ohl_session::{Kind, versions::MAIN};
use ohl_store_pg::Network;
use ohl_store_pg::rights::RightsCommand as R;

use crate::client::{Joined, NetJoin, join_network};
use crate::network_tests::{add_user, local, moved, net_options};
use crate::rights_tests::pump;
use crate::routes_tests::{admin, model, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

/// A user's decision on every route the branch changed, each on the state
/// of the branch as it is ([`crate::on_branch`]).
fn decided(j: &Joined, next: &mut u64, name: &str, approve: bool) -> Result<String, String> {
    use crate::on_branch::BranchAsk;
    let s = crate::on_branch_tests::standing(j, next, name)?;
    let mut done = Err("the branch changed no route".to_owned());
    for (route, _) in &s.decide {
        let ask = BranchAsk::Decide {
            branch: name.into(),
            seen: s.seen.clone(),
            route: route.clone(),
            approve,
            comment: String::new(),
            over: Vec::new(),
        };
        done = crate::on_branch_tests::put_to(j, next, "CH", ask).map(|x| format!("{x:?}"));
        done.as_ref().map_err(Clone::clone)?;
    }
    done
}

/// A merge as the Routes page makes it: worked out, then made for the
/// state it was worked out at.
fn merged_as_shown(j: &Joined, next: &mut u64, name: &str) -> Result<String, String> {
    use crate::on_branch::BranchAsk;
    let p = crate::on_branch_tests::plan(j, next, name, Default::default())?;
    let ask = BranchAsk::Merge {
        branch: name.into(),
        seen: p.seen,
        routes: None,
        message: None,
        choices: Default::default(),
    };
    crate::on_branch_tests::put_to(j, next, "CH", ask).map(|x| format!("{x:?}"))
}

/// A user's request on `line` of model `CH`, answered (an approval, and a
/// merge without a message, as the Routes page asks for them).
pub(crate) fn ask(j: &Joined, next: &mut u64, line: &str, op: Op) -> Result<String, String> {
    match &op {
        Op::DecideRouteApproval {
            name,
            route: None,
            approve,
            comment,
            right: None,
        } if comment.is_empty() => return decided(j, next, name, *approve),
        Op::MergeRouteBranch {
            name,
            message: None,
            ..
        } => return merged_as_shown(j, next, name),
        _ => {}
    }
    *next += 1;
    let id = *next;
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: "CH".into(),
            op,
            line: line.into(),
        })
        .map_err(|e| e.to_string())?;
    let got = pump(
        j,
        &mut Vec::new(),
        |x| matches!(x, ServerMsg::Response { id: i, .. } if *i == id),
    );
    match got.last() {
        Some(ServerMsg::Response { result, .. }) => result.clone(),
        other => Err(format!("no answer: {other:?}")),
    }
}

pub(crate) fn join(server: &Server, who: &str) -> Joined {
    let j = join_network(
        &server.invitation_for(who),
        who,
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    pump(&j, &mut Vec::new(), |m| matches!(m, ServerMsg::Network(_)));
    j
}

/// [`join`] again once the server let the user's connection go.
pub(crate) fn rejoin(server: &Server, who: &str) -> Joined {
    for _ in 0..200 {
        match join_network(
            &server.invitation_for(who),
            who,
            &NetJoin::default(),
            &mut |_| {},
        ) {
            Ok(j) => {
                pump(&j, &mut Vec::new(), |m| matches!(m, ServerMsg::Network(_)));
                return j;
            }
            Err(e) if e.to_string().contains("connected already") => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(e) => panic!("{e}"),
        }
    }
    panic!("{who} not let go")
}

pub(crate) fn on_branch(branch: &str, route: &str) -> Scope {
    Scope {
        line: Some("CH".into()),
        route: Some(route.into()),
        branch: Some(branch.into()),
        ..Scope::default()
    }
}

pub(crate) fn grant(
    url: &str,
    by: &str,
    to: &str,
    role: &str,
    scope: Scope,
) -> Result<String, String> {
    admin(
        url,
        by,
        R::Assign {
            subject: Subject::User(to.into()),
            role: Some(role.into()),
            deny: false,
            scope,
            note: String::new(),
        },
    )
}

pub(crate) fn new_branch(name: &str, routes: &[&str]) -> Op {
    Op::CreateRouteBranch {
        name: name.into(),
        routes: routes.iter().map(|r| (*r).to_owned()).collect(),
        from: MAIN.into(),
        description: String::new(),
    }
}

fn merge(name: &str) -> Op {
    Op::MergeRouteBranch {
        name: name.into(),
        routes: None,
        message: Some(format!("{name} merged")),
        choices: Default::default(),
    }
}

fn decide(name: &str, approve: bool) -> Op {
    Op::DecideRouteApproval {
        name: name.into(),
        route: None,
        approve,
        comment: String::new(),
        right: None,
    }
}

/// Each object of `line` of model `CH` (its JSON as written).
pub(crate) fn rows(url: &str, line: &str) -> BTreeMap<(String, String), String> {
    let mut c = postgres::Client::connect(url, postgres::NoTls).unwrap();
    c.query(
        "SELECT kind, id, json FROM object WHERE line_id = 'CH' AND branch = $1 AND gone = 0",
        &[&line],
    )
    .unwrap()
    .into_iter()
    .map(|r| ((r.get(0), r.get(1)), r.get(2)))
    .collect()
}

#[test]
fn branches_over_routes_on_the_server() {
    let Some((cluster, url)) = one_model("rbranch", 400) else {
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
    let net = Network::connect(&url).unwrap();
    // ben, dan: designers of route 1; cleo: nothing; rita: checker of
    // route 1.
    add_user(&net, "ben", "designer", route_scope(&r1));
    add_user(&net, "dan", "designer", route_scope(&r1));
    add_user(&net, "cleo", "viewer", route_scope(&r2));
    add_user(&net, "rita", "checker", route_scope(&r1));
    add_user(&net, "vic", "viewer", route_scope(&r1));
    add_user(&net, "zed", "viewer", route_scope(&r2));
    drop(net);
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let (ben, dan, rita, adm) = (
        join(&server, "ben"),
        join(&server, "dan"),
        join(&server, "rita"),
        join(&server, "admin"),
    );
    // Made by who may edit its routes: ben over route 1, not over route 2.
    let e = ask(&ben, &mut n, MAIN, new_branch("wide", &[&r1, &r2])).unwrap_err();
    assert!(
        e.contains("no access") || e.contains("may edit nothing"),
        "{e}"
    );
    ask(&ben, &mut n, MAIN, new_branch("work", &[&r1])).unwrap();
    // Worked on by its maker; not by another designer of the route.
    ask(
        &ben,
        &mut n,
        "work",
        moved(&s1, [p1[0] + 0.5, p1[1], p1[2]]),
    )
    .unwrap();
    let e = ask(
        &dan,
        &mut n,
        "work",
        moved(&s1, [p1[0] + 0.7, p1[1], p1[2]]),
    )
    .unwrap_err();
    assert!(e.contains("may not work on"), "{e}");
    ask(
        &ben,
        &mut n,
        "work",
        Op::Commit {
            message: "T moved".into(),
        },
    )
    .unwrap();
    // A grant on the branch (by its maker): cleo works on it, on route 1,
    // and on nothing of main.
    grant(&url, "ben", "cleo", "designer", on_branch("work", &r1)).unwrap();
    let e = grant(&url, "dan", "cleo", "designer", on_branch("work", &r1)).unwrap_err();
    assert!(e.contains("may not give rights on branch work"), "{e}");
    let cleo = join(&server, "cleo");
    ask(
        &cleo,
        &mut n,
        "work",
        moved(&s1, [p1[0] + 0.6, p1[1], p1[2]]),
    )
    .unwrap();
    let e = ask(&cleo, &mut n, MAIN, moved(&s1, [p1[0] + 0.6, p1[1], p1[2]])).unwrap_err();
    assert!(!e.is_empty());
    let e = ask(
        &cleo,
        &mut n,
        "work",
        moved(&s2, [p2[0] + 0.6, p2[1], p2[2]]),
    )
    .unwrap_err();
    assert!(e.contains("working set") || e.contains("may not"), "{e}");
    ask(
        &cleo,
        &mut n,
        "work",
        Op::Commit {
            message: "cleo".into(),
        },
    )
    .unwrap();
    // Its record changed by its maker only (and the routes' admins).
    let state = |s| Op::SetRouteBranchState {
        name: "work".into(),
        state: s,
    };
    use ohl_session::route_branches::BranchState;
    let e = ask(&cleo, &mut n, "work", state(BranchState::Stage)).unwrap_err();
    assert!(e.contains("may not change"), "{e}");
    ask(&ben, &mut n, MAIN, state(BranchState::Stage)).unwrap();
    ask(&ben, &mut n, MAIN, state(BranchState::Open)).unwrap();
    // R4's grants on a branch are the network's here.
    let e = ask(
        &ben,
        &mut n,
        MAIN,
        Op::RevokeOnBranch {
            name: "work".into(),
            id: 1,
        },
    )
    .unwrap_err();
    assert!(e.contains("ohl network rights"), "{e}");
    // Route 1 protected: the merge waits for an approval by somebody else
    // with review on the route (never its maker).
    admin(
        &url,
        "admin",
        R::SetRoute {
            route: r1.clone(),
            owner_group: None,
            built: None,
            protected: Some(true),
        },
    )
    .unwrap();
    let e = ask(&ben, &mut n, MAIN, merge("work")).unwrap_err();
    assert!(e.contains("protected"), "{e}");
    ask(
        &ben,
        &mut n,
        "work",
        Op::SubmitRouteBranch {
            route: None,
            name: "work".into(),
            reviewers: vec!["rita".into()],
            note: String::new(),
        },
    )
    .unwrap();
    let e = ask(&ben, &mut n, MAIN, decide("work", true)).unwrap_err();
    assert!(e.contains("another user approves"), "{e}");
    let e = ask(&dan, &mut n, MAIN, decide("work", true)).unwrap_err();
    assert!(e.contains("needs review on the route"), "{e}");
    // The maker's grant of checker is capped by the maker's rights, which
    // hold no review (R4).
    grant(&url, "ben", "dan", "checker", on_branch("work", &r1)).unwrap();
    drop(dan);
    let dan = rejoin(&server, "dan");
    let e = ask(&dan, &mut n, MAIN, decide("work", true)).unwrap_err();
    assert!(e.contains("needs review on the route"), "{e}");
    // A checker of the route approves its part, without a right on the
    // branch (question 38, 2026-12-25).
    ask(&rita, &mut n, MAIN, decide("work", true)).unwrap();
    // The branches and their refs per route, and the map's overlay, to
    // who sees them (R5's protocol, additive); not to zed (route 2 only).
    let branches = |j: &Joined| {
        j.link
            .send(ClientMsg::RouteBranches { model: "CH".into() })
            .unwrap();
        match pump(j, &mut Vec::new(), |m| {
            matches!(m, ServerMsg::RouteBranches { .. })
        })
        .pop()
        {
            Some(ServerMsg::RouteBranches { result, .. }) => result.unwrap(),
            other => panic!("{other:?}"),
        }
    };
    let overlay = |j: &Joined| {
        j.link
            .send(ClientMsg::BranchOverlay {
                model: "CH".into(),
                branch: "work".into(),
            })
            .unwrap();
        match pump(j, &mut Vec::new(), |m| {
            matches!(m, ServerMsg::BranchOverlay { .. })
        })
        .pop()
        {
            Some(ServerMsg::BranchOverlay { result, .. }) => result,
            other => panic!("{other:?}"),
        }
    };
    let rows_b = branches(&ben);
    let work = rows_b.iter().find(|b| b.name == "work").unwrap();
    assert_eq!((work.maker.as_str(), work.state.as_str()), ("ben", "open"));
    assert_eq!(work.routes.len(), 1);
    assert_eq!(work.routes[0].route, r1);
    assert!(work.routes[0].base.is_some() && !work.routes[0].merged);
    assert!(work.waiting.is_empty(), "{:?}", work.waiting);
    let o = overlay(&ben).unwrap();
    let t1 = o
        .objects
        .iter()
        .find(|x| x.kind == "structure" && x.id == s1)
        .expect("the structure moved on the branch");
    assert_eq!(t1.how, "changed");
    let b = t1.bounds.unwrap();
    assert!(
        b[0] <= p1[0] + 0.6 + 1e-6 && b[2] >= p1[0] + 0.6 - 1e-6,
        "{b:?}"
    );
    let zed = join(&server, "zed");
    assert!(branches(&zed).iter().all(|b| b.name != "work"));
    let e = overlay(&zed).unwrap_err();
    assert_eq!(e, ohl_session::rights::HIDDEN_REFUSAL);
    // A replica of route 1 (vic's working set) told the merge's rows.
    let file = cluster.scratch().join("vic.ohl");
    let vic = join_network(
        &server.invitation_for("vic"),
        "vic",
        &NetJoin {
            working_set: Some(ohl_session::working_set::WorkingSetSpec {
                name: String::new(),
                model: "CH".into(),
                picks: vec![ohl_session::working_set::Pick::Route { route: r1.clone() }],
            }),
            file: Some(file),
            ..NetJoin::default()
        },
        &mut |_| {},
    )
    .unwrap();
    ask(&ben, &mut n, "work", merge("work")).unwrap();
    let got = pump(
        &vic,
        &mut Vec::new(),
        |m| matches!(m, ServerMsg::Rows(r) if r.user.as_deref() == Some("ben")),
    );
    let Some(ServerMsg::Rows(r)) = got.last() else {
        panic!("{got:?}")
    };
    assert!(
        r.what.as_deref().is_some_and(|w| w.contains("work")),
        "{:?}",
        r.what
    );
    let main = rows(&url, MAIN);
    let t: serde_json::Value =
        serde_json::from_str(&main[&("structure".to_owned(), s1.clone())]).unwrap();
    assert!((t["position"][0].as_f64().unwrap() - (p1[0] + 0.6)).abs() < 1e-9);
    // Tags of a route by who edits it; snapshots by network admins.
    let tag = |route: &str| Op::TagRoute {
        route: route.into(),
        name: "ifc".into(),
        at: None,
        note: String::new(),
    };
    ask(&ben, &mut n, MAIN, tag(&r1)).unwrap();
    assert!(ask(&ben, &mut n, MAIN, tag(&r2)).is_err());
    let snap = Op::TakeSnapshot {
        name: "s1".into(),
        note: String::new(),
    };
    let e = ask(&ben, &mut n, MAIN, snap.clone()).unwrap_err();
    assert!(e.contains("network admins"), "{e}");
    ask(&adm, &mut n, MAIN, snap).unwrap();
    // Audited.
    let audit = Network::connect(&url)
        .unwrap()
        .audit_after(0, 1000)
        .unwrap();
    let acts: Vec<&str> = audit
        .iter()
        .filter(|(_, a)| a[2] == "route_branch")
        .map(|(_, a)| a[4].as_str())
        .collect();
    assert!(acts.iter().any(|a| a.contains("merged")), "{acts:?}");
    assert!(acts.len() >= 7, "{acts:?}");
}

/// A small generator (the property's random choices, by seed).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.next() as usize % v.len()]
    }
}

/// The property (R5's item 2): random commands, branches, widenings,
/// grants on branches, submissions, approvals and merges of random users
/// on the server — after each act accepted, every object of main it
/// changed is one its user may change on main, and every object of a
/// branch it changed (not as main has it: brought from there) one its
/// user may change on that branch, by the network's one function on the
/// rights as they are.
#[test]
fn no_user_writes_outside_their_rights_on_branches_over_routes() {
    let Some((_cluster, url)) = one_model("rbprop", 400) else {
        return;
    };
    let m = model(&url, "CH");
    let routes: Vec<String> = m.routes.iter().take(3).cloned().collect();
    let structures: Vec<(String, [f64; 3], Vec<String>)> = m
        .structures
        .iter()
        .filter(|(_, (r, _))| r.iter().any(|x| routes.contains(x)))
        .map(|(id, (r, p))| (id.clone(), *p, r.clone()))
        .collect();
    let net = Network::connect(&url).unwrap();
    let users = ["ben", "dan", "cleo", "rita", "max"];
    add_user(&net, "ben", "designer", route_scope(&routes[0]));
    add_user(&net, "dan", "designer", route_scope(&routes[1]));
    add_user(&net, "cleo", "viewer", route_scope(&routes[0]));
    add_user(&net, "rita", "checker", route_scope(&routes[0]));
    add_user(&net, "max", "route_admin", route_scope(&routes[2]));
    drop(net);
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut joined: BTreeMap<&str, Joined> = users.iter().map(|u| (*u, join(&server, u))).collect();
    let mut rng = Rng(0x5eed_0517);
    let mut n = 0u64;
    let mut branches: Vec<String> = Vec::new();
    let mut makers: BTreeMap<String, &str> = BTreeMap::new();
    let (mut accepted, mut refused) = (0, 0);
    let mut why: BTreeMap<String, usize> = BTreeMap::new();
    let mut done: BTreeMap<String, usize> = BTreeMap::new();
    let steps: usize = std::env::var("OHL_R5_STEPS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(160);
    for step in 0..steps {
        let user = *rng.pick(&users);
        let lines: Vec<String> = std::iter::once(MAIN.to_owned())
            .chain(branches.iter().cloned())
            .collect();
        let line = rng.pick(&lines).clone();
        // Half the time one of the user's own branches (else anyone's).
        let own: Vec<String> = branches
            .iter()
            .filter(|x| makers[*x] == user)
            .cloned()
            .collect();
        let b = if !own.is_empty() && rng.next().is_multiple_of(2) {
            rng.pick(&own).clone()
        } else if branches.is_empty() {
            String::new()
        } else {
            rng.pick(&branches).clone()
        };
        let r = rng.pick(&routes).clone();
        let op = match rng.next() % 14 {
            0 | 13 => {
                let name = format!("b{step}");
                let own = &routes[users.iter().position(|u| *u == user).unwrap_or(0) % 3];
                let mut rs = vec![if rng.next().is_multiple_of(2) {
                    own.as_str()
                } else {
                    r.as_str()
                }];
                if rng.next().is_multiple_of(3) {
                    rs.push(rng.pick(&routes));
                }
                rs.dedup();
                Some((MAIN.to_owned(), new_branch(&name, &rs), Some(name)))
            }
            1 if !b.is_empty() => {
                // A grant on a branch, by somebody (refused or not).
                let to = *rng.pick(&users);
                // By its maker half the time (else by anybody).
                let by = if rng.next().is_multiple_of(2) {
                    makers[&b]
                } else {
                    user
                };
                let _ = grant(&url, by, to, "designer", on_branch(&b, &r));
                None
            }
            2 if !b.is_empty() => Some((
                line.clone(),
                Op::WidenRouteBranch {
                    name: b.clone(),
                    route: r.clone(),
                },
                None,
            )),
            3 if !b.is_empty() => Some((
                b.clone(),
                Op::Commit {
                    message: "c".into(),
                },
                None,
            )),
            4 if !b.is_empty() => {
                // Asked for directly, or as the Routes page does.
                let mut op = merge(&b);
                if let Op::MergeRouteBranch { message, .. } = &mut op
                    && step.is_multiple_of(2)
                {
                    *message = None;
                }
                Some((b.clone(), op, None))
            }
            5 if !b.is_empty() => Some((
                b.clone(),
                Op::SubmitRouteBranch {
                    route: None,
                    name: b.clone(),
                    reviewers: vec!["rita".into(), "max".into()],
                    note: String::new(),
                },
                None,
            )),
            6 if !b.is_empty() => Some((
                MAIN.to_owned(),
                decide(&b, !rng.next().is_multiple_of(4)),
                None,
            )),
            7 if !b.is_empty() => Some((
                b.clone(),
                Op::BringInRouteBranch {
                    name: b.clone(),
                    choices: Default::default(),
                },
                None,
            )),
            8 => Some((line.clone(), Op::Undo, None)),
            _ => {
                // Half the time on the user's own route (else anywhere).
                let home = &routes[users.iter().position(|u| *u == user).unwrap_or(0) % 3];
                let mine: Vec<_> = structures
                    .iter()
                    .filter(|s| s.2.contains(home))
                    .cloned()
                    .collect();
                let (id, p, _) = if rng.next().is_multiple_of(2) && !mine.is_empty() {
                    rng.pick(&mine).clone()
                } else {
                    rng.pick(&structures).clone()
                };
                let dx = (rng.next() % 7) as f64 * 0.1 + 0.1;
                Some((line.clone(), moved(&id, [p[0] + dx, p[1], p[2]]), None))
            }
        };
        let Some((on, op, made)) = op else {
            continue;
        };
        let watched: Vec<String> = std::iter::once(MAIN.to_owned())
            .chain(branches.iter().cloned())
            .collect();
        let before: BTreeMap<String, _> =
            watched.iter().map(|l| (l.clone(), rows(&url, l))).collect();
        let what = format!("{op:?}");
        let mut answer = ask(&joined[user], &mut n, &on, op.clone());
        let let_go = |e: &String| e.contains("not joined") || e.contains("not connected");
        if answer.as_ref().is_err_and(let_go) {
            // Let go when their rights changed (the connection closed by
            // now, or not yet): joining again.
            drop(joined.remove(user));
            joined.insert(user, rejoin(&server, user));
            answer = ask(&joined[user], &mut n, &on, op);
        }
        match answer {
            Ok(_) => {
                accepted += 1;
                let kind: String = what.chars().take_while(|c| c.is_alphanumeric()).collect();
                let place = if on == MAIN { "main" } else { "branch" };
                *done.entry(format!("{kind} on {place}")).or_insert(0) += 1;
            }
            Err(e) => {
                refused += 1;
                let short: String = e.chars().take(48).collect();
                *why.entry(short).or_insert(0) += 1;
                continue;
            }
        }
        if let Some(name) = made {
            makers.insert(name.clone(), user);
            branches.push(name);
        }
        // The oracle: the rights as they are, the branches' records.
        let net = Network::connect(&url).unwrap();
        let rights = net.rights().unwrap().compile(user, &NoModels);
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        let record: BTreeMap<String, (String, Vec<String>)> = c
            .query(
                "SELECT b.name, b.maker, COALESCE(array_agg(r.route) FILTER (WHERE NOT r.merged),
                     '{}') FROM route_branch b LEFT JOIN route_branch_route r
                   ON r.line_id = b.line_id AND r.branch = b.name
                 WHERE b.line_id = 'CH' GROUP BY 1, 2",
                &[],
            )
            .unwrap()
            .into_iter()
            .map(|r| (r.get(0), (r.get(1), r.get(2))))
            .collect();
        let routes_of = |kind: &str, id: &str| -> Vec<String> {
            m.structures
                .get(id)
                .filter(|_| kind == "structure")
                .map(|(r, _)| r.clone())
                .or_else(|| m.sections.get(id).filter(|_| kind == "section").cloned())
                .unwrap_or_default()
        };
        let main_after = rows(&url, MAIN);
        for l in &watched {
            let after = if l == MAIN {
                main_after.clone()
            } else {
                rows(&url, l)
            };
            let was = &before[l];
            let keys: BTreeSet<&(String, String)> = was.keys().chain(after.keys()).collect();
            for key in keys {
                let (a, w) = (after.get(key), was.get(key));
                if a == w || (l != MAIN && a.is_some() && a == main_after.get(key)) {
                    continue;
                }
                let Ok(kind) = Kind::parse(&key.0) else {
                    continue;
                };
                if !matches!(kind, Kind::Structure | Kind::Section) {
                    continue;
                }
                let p = match (w, a) {
                    (None, Some(_)) => Permission::Create,
                    (Some(_), None) => Permission::Delete,
                    _ => Permission::Edit,
                };
                let rs = routes_of(&key.0, &key.1);
                let t = Target::object(
                    "CH",
                    kind,
                    &key.1,
                    Placement {
                        bounds: None,
                        routes: &rs,
                    },
                );
                let ok = if l == MAIN {
                    rights.allows(p, &t)
                } else {
                    let Some((maker, covered)) = record.get(l) else {
                        continue;
                    };
                    let br = BranchRef {
                        line: "CH",
                        name: l,
                        maker,
                        routes: covered,
                    };
                    rights.allows(
                        p,
                        &Target::OnBranch {
                            branch: br,
                            target: &t,
                        },
                    )
                };
                assert!(ok, "step {step}: {user} changed {key:?} on {l} by {what}");
            }
        }
    }
    eprintln!("{accepted} acts accepted {done:?}, {refused} refused: {why:#?}");
    for k in [
        "Do on branch",
        "Commit on branch",
        "CreateRouteBranch on main",
        "MergeRouteBranch on branch",
    ] {
        assert!(done.contains_key(k), "{k}: {done:?}");
    }
    assert!(
        accepted > 10 && refused > 5,
        "{accepted} accepted, {refused} refused"
    );
}

/// R5's protocol is additive (protocol 4 kept): the messages an older
/// client sends and reads keep their form, and the new ones are only
/// answers to its own questions (a client that never asks never gets
/// one; the scenario above runs on the older messages alone besides).
#[test]
fn older_clients_messages_keep_their_form() {
    for old in [
        r#"{"type":"route_detail","model":"CH","route":"L001"}"#,
        r#"{"type":"request_on","id":3,"model":"CH","op":{"op":"merge_route_branch","name":"work","routes":null,"message":null,"choices":{}},"line":"main"}"#,
        r#"{"type":"working_sets"}"#,
    ] {
        let m: ClientMsg = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::to_string(&m).unwrap(), old);
    }
    let old = r#"{"type":"route_detail","model":"CH","result":{"Err":"no"}}"#;
    let m: ServerMsg = serde_json::from_str(old).unwrap();
    assert_eq!(serde_json::to_string(&m).unwrap(), old);
    let new = serde_json::to_string(&ClientMsg::RouteBranches { model: "CH".into() }).unwrap();
    assert_eq!(new, r#"{"type":"route_branches","model":"CH"}"#);
}

/// R5's measures (`OHL_R5_BENCH_PYLONS=12000 … --ignored`, the synthetic
/// country as one model, through the server): a commit of one route on
/// main, a branch over a route made, 20 structures moved and committed on
/// it and merged (three rounds), the branches and the overlay asked, and
/// a replica of the route catching up after a merge (joining again with
/// its file). Printed as one JSON line.
#[test]
#[ignore]
fn measured_on_the_server() {
    let pylons: usize = std::env::var("OHL_R5_BENCH_PYLONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(400);
    let t = std::time::Instant::now();
    let Some((cluster, url)) = one_model("r5bench", pylons) else {
        return;
    };
    let import_s = t.elapsed().as_secs_f64();
    let m = model(&url, "CH");
    // The route with the most structures of its own.
    let own = |r: &String| {
        m.structures
            .values()
            .filter(|(x, _)| x.len() == 1 && x[0] == *r)
            .count()
    };
    let r1 = m.routes.iter().max_by_key(|r| own(r)).unwrap().clone();
    let mine: Vec<(String, [f64; 3])> = m
        .structures
        .iter()
        .filter(|(_, (r, _))| r.len() == 1 && r[0] == r1)
        .map(|(id, (_, p))| (id.clone(), *p))
        .collect();
    let net = Network::connect(&url).unwrap();
    add_user(&net, "ben", "designer", route_scope(&r1));
    add_user(&net, "vic", "viewer", route_scope(&r1));
    drop(net);
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let ben = join(&server, "ben");
    let mut n = 0u64;
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    let p50 = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let (mut commit, mut made, mut merged, mut overlay, mut listed) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (round, (id, p)) in mine.iter().take(3).enumerate() {
        ask(&ben, &mut n, MAIN, moved(id, [p[0] + 0.01, p[1], p[2]])).unwrap();
        let t = std::time::Instant::now();
        ask(
            &ben,
            &mut n,
            MAIN,
            Op::Commit {
                message: format!("route {round}"),
            },
        )
        .unwrap();
        commit.push(ms(t));
    }
    // The replica of route 1, then let go.
    let file = cluster.scratch().join("vic.ohl");
    let spec = ohl_session::working_set::WorkingSetSpec {
        name: String::new(),
        model: "CH".into(),
        picks: vec![ohl_session::working_set::Pick::Route { route: r1.clone() }],
    };
    let vjoin = |file: &std::path::Path| {
        join_network(
            &server.invitation_for("vic"),
            "vic",
            &NetJoin {
                working_set: Some(spec.clone()),
                file: Some(file.to_path_buf()),
                ..NetJoin::default()
            },
            &mut |_| {},
        )
        .unwrap()
    };
    let t = std::time::Instant::now();
    let vic = vjoin(&file);
    let replica_first_ms = ms(t);
    drop(vic);
    for round in 0..3 {
        let name = format!("work{round}");
        let t = std::time::Instant::now();
        ask(&ben, &mut n, MAIN, new_branch(&name, &[&r1])).unwrap();
        made.push(ms(t));
        for (id, p) in mine.iter().skip(3 + round * 20).take(20) {
            ask(&ben, &mut n, &name, moved(id, [p[0] + 0.02, p[1], p[2]])).unwrap();
        }
        ask(
            &ben,
            &mut n,
            &name,
            Op::Commit {
                message: "20 moved".into(),
            },
        )
        .unwrap();
        let t = std::time::Instant::now();
        ben.link
            .send(ClientMsg::BranchOverlay {
                model: "CH".into(),
                branch: name.clone(),
            })
            .unwrap();
        pump(&ben, &mut Vec::new(), |m| {
            matches!(m, ServerMsg::BranchOverlay { .. })
        });
        overlay.push(ms(t));
        let t = std::time::Instant::now();
        ben.link
            .send(ClientMsg::RouteBranches { model: "CH".into() })
            .unwrap();
        pump(&ben, &mut Vec::new(), |m| {
            matches!(m, ServerMsg::RouteBranches { .. })
        });
        listed.push(ms(t));
        let t = std::time::Instant::now();
        ask(&ben, &mut n, &name, merge(&name)).unwrap();
        merged.push(ms(t));
    }
    // The replica joining again: what differs after three merges.
    std::thread::sleep(std::time::Duration::from_millis(300));
    let t = std::time::Instant::now();
    let vic = vjoin(&file);
    let replica_again_ms = ms(t);
    drop(vic);
    println!(
        "{}",
        serde_json::json!({
            "pylons": pylons,
            "structures": m.structures.len(),
            "route": r1,
            "import_s": import_s,
            "commit_one_route_ms": commit,
            "commit_one_route_p50_ms": p50(commit.clone()),
            "branch_made_ms": made,
            "overlay_ms": overlay,
            "branches_listed_ms": listed,
            "merge_20_ms": merged,
            "merge_20_p50_ms": p50(merged.clone()),
            "replica_first_join_ms": replica_first_ms,
            "replica_catch_up_after_3_merges_ms": replica_again_ms,
        })
    );
}

/// A job failed inside and the database could not be read again: nothing
/// is taken until it can, and the refusal says nothing of the error (it is
/// in the server's log).
#[test]
fn a_network_not_read_again_takes_nothing_and_says_nothing_of_the_error() {
    let Some((cluster, url)) = one_model("unread", 400) else {
        return;
    };
    add_user(
        &Network::connect(&url).unwrap(),
        "bob",
        "designer",
        Scope::network(),
    );
    let m = model(&url, "CH");
    let (id, (_, p)) = m.structures.iter().next().unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let before = rows(&url, MAIN);
    let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    // The table of the lines under another name, for a while.
    c.batch_execute("ALTER TABLE line RENAME TO line_aside")
        .unwrap();
    let error = c.query("SELECT id FROM line", &[]).unwrap_err();
    let error = error.as_db_error().unwrap().message().to_owned();
    let (tx, rx) = tokio::sync::oneshot::channel();
    server
        .jobs
        .send(crate::server::Job::Panic { reply: tx })
        .unwrap();
    assert!(rx.blocking_recv().unwrap().is_err());
    let mv = || moved(id, [p[0] + 1.0, p[1], p[2]]);
    let refused = ask(&bob, &mut n, MAIN, mv()).unwrap_err();
    assert!(
        refused.contains("could not read its data again"),
        "{refused}"
    );
    for part in [error.as_str(), "relation", "SQL", "line_aside", "database"] {
        assert!(!refused.contains(part), "{part}: {refused}");
    }
    assert_eq!(rows(&url, MAIN), before);
    // There again: taken again.
    c.batch_execute("ALTER TABLE line_aside RENAME TO line")
        .unwrap();
    ask(&bob, &mut n, MAIN, mv()).unwrap();
    assert_ne!(rows(&url, MAIN), before);
    drop((bob, c));
    server.stop();
    drop(cluster);
}

/// Branches are not in the server's memory until they are worked on, and
/// the last ones worked on only; edits, undo and merges on them go on as if
/// they were.
#[test]
fn only_the_branches_worked_on_are_in_memory() {
    let Some((cluster, url)) = one_model("resting", 400) else {
        return;
    };
    add_user(
        &Network::connect(&url).unwrap(),
        "bob",
        "designer",
        Scope::network(),
    );
    let m = model(&url, "CH");
    let route = m.routes[0].clone();
    let (id, p) = m
        .structures
        .iter()
        .find(|(_, (r, _))| r.len() == 1 && r[0] == route)
        .map(|(id, (_, p))| (id.clone(), *p))
        .unwrap();
    let awake = |server: &Server| -> u64 {
        let stats = server.probe(crate::network::Probe::Stats).unwrap();
        let stats: serde_json::Value = serde_json::from_str(&stats).unwrap();
        stats["lines_awake"].as_u64().unwrap()
    };
    let join = |server: &Server| {
        join_network(
            &server.invitation_for("bob"),
            "bob",
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap()
    };
    let at = |k: usize| [p[0] + 1.0 + k as f64, p[1], p[2]];
    let mut n = 0u64;
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let bob = join(&server);
    for k in 0..20 {
        let name = format!("b{k}");
        let op = Op::CreateRouteBranch {
            name: name.clone(),
            routes: vec![route.clone()],
            from: MAIN.into(),
            description: String::new(),
        };
        ask(&bob, &mut n, MAIN, op).unwrap();
        ask(&bob, &mut n, &name, moved(&id, at(k))).unwrap();
    }
    // The model's own and the sixteen worked on last.
    assert_eq!(awake(&server), 17);
    drop(bob);
    server.stop();
    let before: Vec<_> = (0..20).map(|k| rows(&url, &format!("b{k}"))).collect();

    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    // What each changes is read after the start, nobody asking; none stays
    // in memory for it.
    let started = std::time::Instant::now();
    loop {
        let stats = server.probe(crate::network::Probe::Stats).unwrap();
        let stats: serde_json::Value = serde_json::from_str(&stats).unwrap();
        if stats["branches_reading"] == 0 {
            assert_eq!(stats["branches_read"], 20);
            break;
        }
        assert!(started.elapsed().as_secs() < 60, "{stats}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(awake(&server), 1);
    let bob = join(&server);
    // Its page is read without it.
    crate::on_branch_tests::standing(&bob, &mut n, "b3").unwrap();
    assert_eq!(awake(&server), 1);
    // Its edit of before undone, another made and committed.
    ask(&bob, &mut n, "b3", Op::Undo).unwrap();
    assert_eq!(awake(&server), 2);
    assert_ne!(rows(&url, "b3"), before[3]);
    ask(&bob, &mut n, "b3", moved(&id, at(30))).unwrap();
    let op = Op::Commit {
        message: "moved".into(),
    };
    ask(&bob, &mut n, "b3", op).unwrap();
    merged_as_shown(&bob, &mut n, "b3").unwrap();
    for k in (0..20).filter(|k| *k != 3) {
        assert_eq!(rows(&url, &format!("b{k}")), before[k], "b{k}");
    }
    drop(bob);
    server.stop();
    assert_eq!(model(&url, "CH").structures[&id].1, at(30));
    drop(cluster);
}
