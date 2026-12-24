// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The admin messages 5 (2026-12-24; OHL-Server's Routes and Branches
//! pages) on a network of one model, on a throwaway PostgreSQL cluster:
//! what a network admin, a route's admin, another route's admin, a library
//! maintainer, a designer and a viewer are told and may do. Who may not see
//! a route or a branch is refused in the same words as for one that is not
//! there, and changes nothing; "what changes" tells who may not make the
//! change nothing but that.

use std::time::{Duration, Instant};

use ohl_session::rights::{HIDDEN_REFUSAL, Permission, RightsCommand, Scope, Subject};
use ohl_session::versions::MAIN;
use ohl_store_pg::Network;

use crate::admin::{
    AdminAsk, AdminReply, AuditFilter, BranchRow, BranchesView, RouteRow, RoutesView, WhatChanges,
};
use crate::client::{Incoming, Joined, NetJoin, join_network};
use crate::network_tests::{add_user, local, moved, net_options};
use crate::routes_tests::{admin as change, model, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

fn ask(j: &mut Joined, ask: AdminAsk) -> Result<AdminReply, String> {
    let id = j.link.admin(ask).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < crate::tests::WAIT, "no answer to {id}");
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::Admin { id: i, result })) if i == id => return result,
            Some(Incoming::Closed(why)) => panic!("closed: {why}"),
            _ => {}
        }
    }
}

/// An operation of a user on `line` of the model, answered.
fn act(j: &mut Joined, id: u64, line: &str, op: Op) -> Result<String, String> {
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: "CH".into(),
            op,
            line: line.into(),
        })
        .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < crate::tests::WAIT, "no answer to {id}");
        if let Some(Incoming::Msg(ServerMsg::Response { id: i, result })) =
            j.link.recv_timeout(Duration::from_millis(20))
            && i == id
        {
            return result;
        }
    }
}

/// Joined, again once the server let an earlier connection go.
fn join(server: &Server, user: &str) -> Joined {
    let started = Instant::now();
    loop {
        match join_network(
            &server.invitation_for(user),
            user,
            &NetJoin::default(),
            &mut |_| {},
        ) {
            Ok(j) => return j,
            Err(e) if e.contains("connected already") && started.elapsed() < crate::tests::WAIT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => panic!("{user}: {e}"),
        }
    }
}

macro_rules! reply {
    ($pat:path, $e:expr) => {
        match $e {
            Ok($pat(x)) => x,
            other => panic!("{other:?}"),
        }
    };
}

fn routes(j: &mut Joined) -> RoutesView {
    *reply!(AdminReply::Routes, ask(j, AdminAsk::Routes))
}

fn branches(j: &mut Joined) -> BranchesView {
    // (Asked again until every branch is read.)
    for _ in 0..200 {
        let v = *reply!(AdminReply::Branches, ask(j, AdminAsk::Branches));
        if v.uncounted == 0 {
            return v;
        }
        std::thread::sleep(Duration::from_millis(130));
    }
    panic!("the branches never read");
}

fn preview(j: &mut Joined, command: &RightsCommand) -> WhatChanges {
    *reply!(
        AdminReply::Preview,
        ask(
            j,
            AdminAsk::Preview {
                command: command.clone()
            }
        )
    )
}

fn row<'a>(v: &'a RoutesView, route: &str) -> &'a RouteRow {
    v.rows.iter().find(|r| r.route == route).expect("the route")
}

fn work(v: &BranchesView) -> &BranchRow {
    v.rows
        .iter()
        .find(|b| b.branch.name == "work")
        .expect("the branch")
}

fn protect(route: &str) -> RightsCommand {
    RightsCommand::SetRoute {
        route: route.into(),
        owner_group: None,
        built: None,
        protected: Some(true),
    }
}

fn grant(to: &str, role: &str, branch: &str, route: &str) -> RightsCommand {
    RightsCommand::Assign {
        subject: Subject::User(to.into()),
        role: Some(role.into()),
        deny: false,
        scope: Scope {
            line: Some("CH".into()),
            route: Some(route.into()),
            branch: Some(branch.into()),
            ..Scope::default()
        },
        note: String::new(),
    }
}

#[test]
fn the_routes_and_branches_pages() {
    let Some((cluster, url)) = one_model("admin-routes", 400) else {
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
    let (s1b, p1b) = m
        .structures
        .iter()
        .find(|(id, (routes, _))| **id != s1 && routes.len() == 1 && routes[0] == r1)
        .map(|(id, (_, p))| (id.clone(), *p))
        .unwrap();
    {
        let net = Network::connect(&url).unwrap();
        // ben, vic, cleo: a designer and viewers of route 1; rosa and otto:
        // the admins of route 1 and of route 2; mia: the cables' maintainer;
        // olga: designer of route 2.
        add_user(&net, "ben", "designer", route_scope(&r1));
        add_user(&net, "vic", "viewer", route_scope(&r1));
        add_user(&net, "cleo", "viewer", route_scope(&r1));
        add_user(&net, "olga", "designer", route_scope(&r2));
        add_user(&net, "rosa", "route_admin", route_scope(&r1));
        add_user(&net, "otto", "route_admin", route_scope(&r2));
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
    change(
        &url,
        "admin",
        RightsCommand::AddGroup {
            name: "east".into(),
            note: String::new(),
        },
    )
    .unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut ben = join(&server, "ben");
    let mut olga = join(&server, "olga");
    let make = |name: &str, r: &str| Op::CreateRouteBranch {
        name: name.into(),
        routes: vec![r.into()],
        from: MAIN.into(),
        description: "taller towers".into(),
    };
    act(&mut ben, 1, MAIN, make("work", &r1)).unwrap();
    act(&mut ben, 2, "work", moved(&s1, [p1[0] + 0.5, p1[1], p1[2]])).unwrap();
    let commit = |m: &str| Op::Commit { message: m.into() };
    act(&mut ben, 3, "work", commit("T moved")).unwrap();
    act(&mut olga, 4, MAIN, make("other", &r2)).unwrap();
    act(
        &mut olga,
        5,
        "other",
        moved(&s2, [p2[0] + 0.5, p2[1], p2[2]]),
    )
    .unwrap();
    // A tag of route 1 named as the branch: not one of its acts.
    act(
        &mut ben,
        6,
        MAIN,
        Op::TagRoute {
            route: r1.clone(),
            name: "issued".into(),
            at: None,
            note: "for tender".into(),
        },
    )
    .unwrap();

    // Each new question.
    let every = |route: &str, branch: &str| {
        vec![
            AdminAsk::Routes,
            AdminAsk::Branches,
            AdminAsk::RouteHistory {
                model: "CH".into(),
                route: route.into(),
                skip: 0,
                limit: 0,
            },
            AdminAsk::ExportRoutes {
                model: "CH".into(),
                routes: vec![route.into()],
                reach: None,
            },
            AdminAsk::BranchPage {
                model: "CH".into(),
                branch: branch.into(),
                checks: true,
            },
            AdminAsk::BranchMembers {
                model: "CH".into(),
                branch: branch.into(),
            },
            AdminAsk::BranchOverlay {
                model: "CH".into(),
                branch: branch.into(),
            },
        ]
    };
    // A designer (a branch's maker too) and a viewer manage nothing: no
    // question of the admin app is answered.
    let mut vic = join(&server, "vic");
    for j in [&mut ben, &mut vic] {
        for q in every(&r1, "work") {
            let e = ask(j, q).unwrap_err();
            assert!(e.contains("manages no rights"), "{e}");
        }
    }
    drop(vic);
    // A library maintainer and another route's admin: route 1 and its
    // branch are not there for them — refused as what does not exist.
    let mut mia = join(&server, "mia");
    let mut otto = join(&server, "otto");
    assert!(routes(&mut mia).rows.is_empty());
    assert_eq!(branches(&mut mia), BranchesView::default());
    let theirs = routes(&mut otto);
    assert_eq!(theirs.rows.len(), 1);
    assert_eq!(theirs.rows[0].route, r2);
    let list = branches(&mut otto);
    assert_eq!(list.total, 1);
    assert_eq!(list.rows[0].branch.name, "other");
    for j in [&mut mia, &mut otto] {
        for (route, branch) in [(r1.as_str(), "work"), ("NOT-THERE", "not there")] {
            for q in every(route, branch).into_iter().skip(2) {
                assert_eq!(ask(j, q.clone()).unwrap_err(), HIDDEN_REFUSAL, "{q:?}");
            }
            for c in [protect(route), grant("cleo", "designer", branch, route)] {
                let w = preview(j, &c);
                assert!(w.users.is_empty(), "{w:?}");
                assert_eq!(
                    w.notes,
                    vec![format!("{HIDDEN_REFUSAL}: saving it will be refused")]
                );
                assert_eq!(
                    ask(j, AdminAsk::Change { command: c }).unwrap_err(),
                    HIDDEN_REFUSAL
                );
            }
        }
        // What another user holds is not told through a change they may
        // not make.
        for c in [
            RightsCommand::SetActive {
                name: "ben".into(),
                active: false,
            },
            RightsCommand::Unassign { id: 2 },
        ] {
            let w = preview(j, &c);
            assert!(w.users.is_empty() && w.notes.len() == 1, "{w:?}");
        }
    }
    {
        let net = Network::connect(&url).unwrap();
        assert!(net.rights().unwrap().routes.is_empty(), "nothing changed");
    }
    drop(mia);

    // Route 1's admin: their route whole, and what its settings change.
    let mut rosa = join(&server, "rosa");
    let v = routes(&mut rosa);
    assert_eq!(v.rows.len(), 1);
    let r = row(&v, &r1);
    assert_eq!(r.admins.as_deref(), Some(&["rosa".to_owned()][..]));
    assert!(r.may_export && r.may_guard && r.may_own && !r.protected);
    assert_eq!(r.tags, vec!["issued".to_owned()]);
    assert_eq!(r.branches, vec!["work".to_owned()]);
    assert!(r.structures > 0 && r.revision.is_some());
    let w = preview(&mut rosa, &protect(&r1));
    let said = w.notes.join("\n");
    assert!(said.contains("protected: no becomes yes"), "{said}");
    assert!(
        said.contains("ben") && !said.contains("olga"),
        "who loses it: {said}"
    );
    assert!(said.contains("1 open branch(es) over it need"), "{said}");
    reply!(
        AdminReply::Done,
        ask(
            &mut rosa,
            AdminAsk::Change {
                command: protect(&r1)
            }
        )
    );
    let owner = RightsCommand::SetRoute {
        route: r1.clone(),
        owner_group: Some("east".into()),
        built: None,
        protected: None,
    };
    assert!(
        preview(&mut rosa, &owner).notes[0].contains("none becomes east"),
        "said"
    );
    reply!(
        AdminReply::Done,
        ask(&mut rosa, AdminAsk::Change { command: owner })
    );
    let v = routes(&mut rosa);
    let r = row(&v, &r1);
    assert!(r.protected && !r.built);
    assert_eq!(r.owner_group.as_deref(), Some("east"));
    assert_eq!(
        preview(&mut rosa, &protect(&r1)).notes,
        vec!["nothing changes".to_owned()]
    );
    // A group that is not there.
    let none = RightsCommand::SetRoute {
        route: r1.clone(),
        owner_group: Some("west".into()),
        built: None,
        protected: None,
    };
    assert!(preview(&mut rosa, &none).notes[0].contains("no group west"));

    // The history, paged.
    let h = reply!(
        AdminReply::RouteHistory,
        ask(
            &mut rosa,
            AdminAsk::RouteHistory {
                model: "CH".into(),
                route: r1.clone(),
                skip: 0,
                limit: 0,
            }
        )
    );
    // The commit on the branch too; main's own marked, once.
    assert_eq!(h.rows.len(), h.total);
    let now: Vec<_> = h.rows.iter().filter(|x| x.main).collect();
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].id, r.revision.clone().unwrap());
    assert_eq!(now[0].tags, vec!["issued".to_owned()]);
    assert!(h.rows.len() > 1 && !h.rows[0].main);
    let first = reply!(
        AdminReply::RouteHistory,
        ask(
            &mut rosa,
            AdminAsk::RouteHistory {
                model: "CH".into(),
                route: r1.clone(),
                skip: 0,
                limit: 1,
            }
        )
    );
    assert_eq!((first.rows.len(), first.total), (1, h.total));
    assert_eq!(first.rows[0], h.rows[0]);
    // Free texts of others are not told to who sees a part of the model.
    let untold = "(told to who sees the whole model)";
    assert_eq!(h.tags[0].made.what, untold);
    assert!(h.rows.iter().all(|r| r.change.what == untold));
    let past = reply!(
        AdminReply::RouteHistory,
        ask(
            &mut rosa,
            AdminAsk::RouteHistory {
                model: "CH".into(),
                route: r1.clone(),
                skip: h.total,
                limit: 0,
            }
        )
    );
    assert!(past.rows.is_empty() && past.total == h.total);

    // The branch: waiting for an approval of the protected route, its page
    // the session's own.
    let list = branches(&mut rosa);
    assert_eq!(list.total, 1);
    let b = work(&list);
    assert_eq!(
        (b.branch.maker.as_str(), b.branch.state.as_str()),
        ("ben", "open")
    );
    assert_eq!(b.branch.waiting, vec![r1.clone()]);
    // The tower and the point of the alignment tied to it.
    assert_eq!((b.objects, b.hidden_routes), (Some(2), 0));
    assert_eq!(b.last.as_ref().unwrap().user, "ben");
    assert_ne!(b.last.as_ref().unwrap().what, "T moved");
    assert_eq!(list.uncounted, 0);
    assert!(b.may_give);
    let page = |checks| AdminAsk::BranchPage {
        model: "CH".into(),
        branch: "work".into(),
        checks,
    };
    let p = reply!(AdminReply::BranchPage, ask(&mut rosa, page(true)));
    let mut kinds: Vec<&str> = p.page.objects.iter().map(|o| o.kind.as_str()).collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["alignment_point", "structure"]);
    assert!(p.page.objects.iter().any(|o| o.id == s1));
    assert_eq!(p.checks, Some(Vec::new()));
    assert!(
        p.page.reads.iter().all(|x| x.route == r1) && p.page.live_more == 0,
        "no other route named or counted: {:?}",
        p.page
    );
    let o = reply!(
        AdminReply::BranchOverlay,
        ask(
            &mut rosa,
            AdminAsk::BranchOverlay {
                model: "CH".into(),
                branch: "work".into()
            }
        )
    );
    assert!(o.objects.iter().any(|x| x.id == s1 && x.bounds.is_some()));

    // Rights on it: a grant shown before it is given, then its member,
    // then taken back.
    let g = grant("cleo", "designer", "work", &r1);
    let w = preview(&mut rosa, &g);
    assert_eq!((w.gaining, w.losing), (1, 0));
    assert!(w.notes.iter().any(|n| n.contains("on branch work only")));
    reply!(
        AdminReply::Done,
        ask(&mut rosa, AdminAsk::Change { command: g })
    );
    // ben, the maker, gives a checker's rights: capped by their own, no
    // review in them.
    change(&url, "ben", grant("vic", "checker", "work", &r1)).unwrap();
    let members = AdminAsk::BranchMembers {
        model: "CH".into(),
        branch: "work".into(),
    };
    let v = loop {
        let v = reply!(AdminReply::BranchMembers, ask(&mut rosa, members.clone()));
        // (The rights changed beside the server are read at its next look.)
        if v.members.len() == 2 {
            break v;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((v.maker.as_str(), v.hidden), ("ben", 0));
    let by = |who: &str| {
        v.members
            .iter()
            .find(|m| m.assignment.subject == Subject::User(who.into()))
            .unwrap()
    };
    assert!(by("cleo").gives.contains(&Permission::Edit) && by("cleo").may_take);
    assert!(!by("vic").gives.contains(&Permission::Review), "capped");
    let route = &v.routes[0];
    assert_eq!(
        (route.route.as_str(), route.guard.as_str()),
        (r1.as_str(), "protected")
    );
    assert_eq!(route.approval.state(), "waiting");
    assert_eq!(route.approvers.as_deref(), Some(&["rosa".to_owned()][..]));
    assert!(v.acts.iter().any(|a| a.user == "ben"));
    let id = by("cleo").assignment.id;
    let take = RightsCommand::Unassign { id };
    // Another's assignment is refused as one that is not there: neither
    // its scope nor that it exists is told.
    for c in [take.clone(), RightsCommand::Unassign { id: 999_999 }] {
        assert_eq!(
            preview(&mut otto, &c).notes,
            vec![format!("{HIDDEN_REFUSAL}: saving it will be refused")]
        );
        assert_eq!(
            ask(&mut otto, AdminAsk::Change { command: c }).unwrap_err(),
            HIDDEN_REFUSAL
        );
    }
    assert_eq!(preview(&mut rosa, &take).losing, 1);
    reply!(
        AdminReply::Done,
        ask(&mut rosa, AdminAsk::Change { command: take })
    );

    // The network's admin: every route; one exported as the command line
    // does, fetched whole, a project file of that route.
    let mut admin = join(&server, "admin");
    let v = routes(&mut admin);
    assert_eq!(v.rows.len(), m.routes.len());
    let list = branches(&mut admin);
    assert_eq!((list.total, list.uncounted), (2, 0));
    let whats: Vec<&str> = list
        .rows
        .iter()
        .filter_map(|r| r.last.as_ref())
        .map(|l| l.what.as_str())
        .collect();
    assert!(whats.contains(&"T moved"), "{whats:?}");
    // Counted again once the branch changed: never an old number kept.
    act(
        &mut ben,
        7,
        "work",
        moved(&s1b, [p1b[0] + 0.5, p1b[1], p1b[2]]),
    )
    .unwrap();
    let list = branches(&mut admin);
    let now = reply!(AdminReply::BranchPage, ask(&mut admin, page(false)));
    let n = now.page.objects.len();
    assert!(n > 2, "the second tower too: {n}");
    assert_eq!((work(&list).objects, list.uncounted), (Some(n), 0));
    let t = reply!(
        AdminReply::Transfer,
        ask(
            &mut admin,
            AdminAsk::ExportRoutes {
                model: "CH".into(),
                routes: vec![r1.clone(), r1.clone()],
                reach: None,
            }
        )
    );
    assert_eq!(t.name, format!("CH-{r1}.ohl"));
    let mut bytes = Vec::new();
    loop {
        let c = reply!(
            AdminReply::Chunk,
            ask(
                &mut admin,
                AdminAsk::Download {
                    token: t.token.clone(),
                    offset: bytes.len() as u64,
                }
            )
        );
        bytes.extend(crate::base64::decode(&c.data).unwrap());
        if c.last {
            break;
        }
    }
    assert_eq!(bytes.len() as u64, t.bytes);
    let file = cluster.scratch().join("got.ohl");
    std::fs::write(&file, &bytes).unwrap();
    let got = ohl_session::Session::open(&file).unwrap();
    assert!(got.line().routes.iter().any(|r| r.id == r1));
    assert!(got.line().structures.iter().any(|s| s.id == s1));
    drop(got);
    // Too many routes: refused by their number, no list in the audit.
    let many: Vec<String> = (0..5000).map(|k| format!("ROUTE-{k:05}")).collect();
    let e = ask(
        &mut admin,
        AdminAsk::ExportRoutes {
            model: "CH".into(),
            routes: many,
            reach: None,
        },
    )
    .unwrap_err();
    assert!(e.contains("5000") && !e.contains("ROUTE-"), "{e}");
    let e = ask(
        &mut rosa,
        AdminAsk::ExportRoutes {
            model: "CH".into(),
            routes: (0..200).map(|k| format!("ROUTE-{k:05}")).collect(),
            reach: None,
        },
    )
    .unwrap_err();
    assert_eq!(e, HIDDEN_REFUSAL);
    // Another connection's file is nobody's.
    assert!(
        ask(
            &mut rosa,
            AdminAsk::Download {
                token: t.token,
                offset: 0
            }
        )
        .is_err()
    );
    let bad = |reach| AdminAsk::ExportRoutes {
        model: "CH".into(),
        routes: vec![r1.clone()],
        reach: Some(reach),
    };
    assert!(ask(&mut admin, bad(-1.0)).is_err());
    assert!(
        ask(
            &mut admin,
            AdminAsk::ExportRoutes {
                model: "CH".into(),
                routes: Vec::new(),
                reach: None
            }
        )
        .is_err()
    );

    // The audit of one branch: made, given, taken back, refused on it —
    // nothing of the other.
    let of = |branch: &str| AdminAsk::Audit {
        filter: AuditFilter {
            branch: branch.into(),
            ..AuditFilter::default()
        },
        before: None,
        limit: 100,
    };
    let a = reply!(AdminReply::Audit, ask(&mut admin, of("CH/work")));
    assert_eq!(a.total as usize, a.rows.len());
    for action in ["route_branch", "rights.assign", "rights.unassign"] {
        assert!(
            a.rows.iter().any(|r| r.action == action),
            "{action}: {:?}",
            a.rows
        );
    }
    assert!(a.rows.iter().all(|r| !r.target.contains("other")));
    assert!(a.rows.iter().all(|r| !r.detail.starts_with("tag ")));
    let o = reply!(AdminReply::Audit, ask(&mut admin, of("CH/other")));
    assert!(o.rows.iter().all(|r| r.user == "olga"), "{:?}", o.rows);
    let t = reply!(AdminReply::Audit, ask(&mut admin, of(&format!("CH/{r1}"))));
    assert_eq!(t.total, 0, "a route's tag is no branch's act: {:?}", t.rows);
    assert!(ask(&mut admin, of("work")).is_err());
    assert!(
        ask(&mut rosa, of("CH/work")).is_err(),
        "network admins only"
    );
    // The refusals of what is hidden are in the audit.
    let refused = reply!(
        AdminReply::Audit,
        ask(
            &mut admin,
            AdminAsk::Audit {
                filter: AuditFilter {
                    user: "otto".into(),
                    action: "refused".into(),
                    ..AuditFilter::default()
                },
                before: None,
                limit: 100,
            }
        )
    );
    let all = reply!(
        AdminReply::Audit,
        ask(
            &mut admin,
            AdminAsk::Audit {
                filter: AuditFilter {
                    text: String::new(),
                    action: "refused".into(),
                    ..AuditFilter::default()
                },
                before: None,
                limit: 1000,
            }
        )
    );
    assert!(
        all.rows.iter().all(|r| r.target.chars().count() <= 301),
        "no endless row"
    );
    for word in ["route history", "export routes", "branch page", "change"] {
        assert!(
            refused.rows.iter().any(|r| r.target.contains(word)),
            "{word}: {:?}",
            refused.rows
        );
    }
    // Reissuing an invitation: said first whether the user is connected.
    let again = |name: &str| RightsCommand::ReissueInvitation { name: name.into() };
    let w = preview(&mut admin, &again("ben"));
    assert!(w.notes.iter().any(|n| n == "ben is connected now"), "{w:?}");
    let w = preview(&mut admin, &again("vic"));
    assert!(w.notes.iter().any(|n| n == "vic is not connected now"));
    assert_eq!(preview(&mut rosa, &again("ben")).notes.len(), 1);
    // Seeing as another user: no question is answered, nothing changes.
    drop((admin, rosa));
    let mut seeing = loop {
        let how = NetJoin {
            see_as: Some("otto".into()),
            ..NetJoin::default()
        };
        match join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}) {
            Ok(j) => break j,
            Err(e) => assert!(e.contains("connected already"), "{e}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut asked = every(&r2, "other");
    asked.push(AdminAsk::Change {
        command: protect(&r2),
    });
    asked.push(AdminAsk::Preview {
        command: protect(&r2),
    });
    for q in asked {
        let e = ask(&mut seeing, q).unwrap_err();
        assert!(e.contains("seeing as another user"), "{e}");
    }
    assert!(
        !Network::connect(&url)
            .unwrap()
            .rights()
            .unwrap()
            .routes
            .get(&r2)
            .is_some_and(|r| r.protected)
    );
    drop((seeing, otto, ben, olga));
    server.stop();
}

#[test]
fn an_older_app_and_server_are_understood() {
    // A filter without the branch, as before; and one not using it sends
    // nothing new.
    let f: AuditFilter = serde_json::from_str(r#"{"user":"bob"}"#).unwrap();
    assert_eq!((f.user.as_str(), f.branch.as_str()), ("bob", ""));
    assert!(!serde_json::to_string(&f).unwrap().contains("branch"));
    let q: AdminAsk =
        serde_json::from_str(r#"{"ask":"route_history","model":"CH","route":"R1"}"#).unwrap();
    assert_eq!(
        q,
        AdminAsk::RouteHistory {
            model: "CH".into(),
            route: "R1".into(),
            skip: 0,
            limit: 0
        }
    );
}
