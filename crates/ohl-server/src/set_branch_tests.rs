// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The branches over a working set listed and merged by the messages of the
//! branches over routes ([`crate::on_branch`], 2026-12-27), on a throwaway
//! PostgreSQL cluster: told to their maker, their team and who sees the
//! whole model, to nobody else; merged by their maker and team alone, for
//! the state looked at, the conflicts with main settled; what they change on
//! a protected route left to its admin; each refusal in the audit.

use ohl_session::rights::{HIDDEN_REFUSAL, RightsCommand};
use ohl_session::versions::{Choices, MAIN, Side};
use ohl_store_pg::Network;

use crate::client::Joined;
use crate::network_tests::{add_user, local, moved, net_options};
use crate::on_branch::{BranchAsk, CHANGED_SINCE};
use crate::on_branch_tests::{Said, audited, plan, put_to, standing};
use crate::rights_tests::pump;
use crate::route_branch_tests::{ask, rejoin, rows};
use crate::routes_tests::{admin, model, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, RouteBranchRow, ServerMsg};

fn listed(j: &Joined) -> Vec<RouteBranchRow> {
    j.link
        .send(ClientMsg::RouteBranches { model: "CH".into() })
        .unwrap();
    let got = pump(j, &mut Vec::new(), |x| {
        matches!(x, ServerMsg::RouteBranches { .. })
    });
    let Some(ServerMsg::RouteBranches {
        result,
        working_sets: true,
        ..
    }) = got.last()
    else {
        panic!("{got:?}")
    };
    result.clone().unwrap()
}

fn merge(branch: &str, seen: &str, choices: Choices) -> BranchAsk {
    BranchAsk::Merge {
        branch: branch.into(),
        seen: seen.into(),
        routes: None,
        message: None,
        choices,
    }
}

#[test]
fn a_branch_over_a_working_set_listed_and_merged() {
    let Some((cluster, url)) = one_model("setbranch", 400) else {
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
    let ((s1, p1), (s2, p2)) = (on(&r1)[0].clone(), on(&r1)[1].clone());
    {
        let net = Network::connect(&url).unwrap();
        // ben: the maker; pia: of the team; dan: another designer of the
        // route; rosa: its admin; olga: another route's designer.
        for (who, role, r) in [
            ("ben", "designer", &r1),
            ("pia", "designer", &r1),
            ("dan", "designer", &r1),
            ("rosa", "route_admin", &r1),
            ("olga", "designer", &r2),
        ] {
            add_user(&net, who, role, route_scope(r));
        }
    }
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut n = 0u64;
    let [ben, pia, dan, rosa, olga, boss] =
        ["ben", "pia", "dan", "rosa", "olga", "admin"].map(|u| rejoin(&server, u));
    let commit = || Op::Commit {
        message: "moved".into(),
    };
    let make = |name: &str, team: &[&str]| Op::CreateWorkingSetBranch {
        name: name.into(),
        from: MAIN.into(),
        routes: vec![r1.clone()],
        team: team.iter().map(|t| (*t).to_owned()).collect(),
    };
    let to = |p: [f64; 3], dx: f64| [p[0] + dx, p[1], p[2]];
    ask(&ben, &mut n, MAIN, make("set", &["pia"])).unwrap();
    // Nothing on it yet: nothing to merge.
    let s = standing(&ben, &mut n, "set").unwrap();
    assert!(s.merge.unwrap().contains("nothing to merge"));
    ask(&ben, &mut n, "set", moved(&s1, to(p1, 0.5))).unwrap();
    let s = standing(&ben, &mut n, "set").unwrap();
    assert!(s.uncommitted && s.merge.unwrap().contains("not committed"));
    ask(&ben, &mut n, "set", commit()).unwrap();

    // Listed to its maker, its team and who sees the model; to others it is
    // not there.
    for j in [&ben, &pia, &boss] {
        let all = listed(j);
        let row = all.iter().find(|b| b.name == "set").unwrap();
        assert_eq!((row.maker.as_str(), row.state.as_str()), ("ben", "open"));
        assert_eq!(row.team.as_deref(), Some(&["pia".to_owned()][..]));
        assert_eq!(row.routes[0].route, r1);
    }
    let main = rows(&url, MAIN);
    let at = standing(&ben, &mut n, "set").unwrap().seen;
    let acts = |at: &str| {
        [
            merge("set", at, Choices::new()),
            BranchAsk::Submit {
                branch: "set".into(),
                seen: at.into(),
                reviewers: vec![],
                note: String::new(),
                route: None,
            },
            BranchAsk::Reject {
                branch: "set".into(),
                seen: at.into(),
                comment: String::new(),
            },
        ]
    };
    for (who, j) in [("dan", &dan), ("rosa", &rosa), ("olga", &olga)] {
        assert!(listed(j).iter().all(|b| b.name != "set"), "{who}");
        let refused = audited(&url, who, "refused").len();
        for q in acts(&at) {
            let e = put_to(j, &mut n, "CH", q).unwrap_err();
            assert_eq!(e, HIDDEN_REFUSAL, "{who}");
        }
        assert_eq!(
            plan(j, &mut n, "set", Choices::new()).unwrap_err(),
            HIDDEN_REFUSAL
        );
        assert_eq!(standing(j, &mut n, "set").unwrap_err(), HIDDEN_REFUSAL);
        assert_eq!(audited(&url, who, "refused").len(), refused + 5, "{who}");
    }
    // Who sees the whole model reads it; neither its maker nor of its team,
    // they do not merge it.
    let s = standing(&boss, &mut n, "set").unwrap();
    assert!(s.merge.unwrap().contains("ben's"));
    let e = put_to(&boss, &mut n, "CH", merge("set", &at, Choices::new())).unwrap_err();
    assert!(e.contains("ben's"), "{e}");
    // Its page and a review: said in words to who works on it.
    let e = put_to(&ben, &mut n, "CH", acts(&at)[1].clone()).unwrap_err();
    assert!(e.contains("not reviewed"), "{e}");
    let page = BranchAsk::Page {
        branch: "set".into(),
        checks: false,
    };
    let e = put_to(&ben, &mut n, "CH", page).unwrap_err();
    assert!(e.contains("no page"), "{e}");
    assert_eq!(rows(&url, MAIN), main, "nothing done yet");

    // Main moved the same structure: a conflict, settled by a choice; what
    // was looked at before is not merged.
    let p = plan(&ben, &mut n, "set", Choices::new()).unwrap();
    assert!(p.conflicts.is_empty() && p.refusal.is_none(), "{p:?}");
    // The structure and its alignment point.
    assert!(p.changes.objects.iter().any(|o| o.id == s1), "{p:?}");
    let looked = p.seen;
    ask(&dan, &mut n, MAIN, moved(&s1, to(p1, 0.8))).unwrap();
    let held = plan(&ben, &mut n, "set", Choices::new()).unwrap();
    assert!(held.refusal.unwrap().contains("no commit records"));
    ask(&dan, &mut n, MAIN, commit()).unwrap();
    let e = put_to(&ben, &mut n, "CH", merge("set", &looked, Choices::new())).unwrap_err();
    assert_eq!(e, CHANGED_SINCE);
    let p = plan(&pia, &mut n, "set", Choices::new()).unwrap();
    assert!(!p.conflicts.is_empty(), "{p:?}");
    let e = put_to(&pia, &mut n, "CH", merge("set", &p.seen, Choices::new())).unwrap_err();
    assert!(e.contains("still to settle"), "{e}");
    let theirs: Choices = (p.conflicts.iter())
        .map(|c| (c.key.clone(), Side::Theirs))
        .collect();
    let p = plan(&pia, &mut n, "set", theirs.clone()).unwrap();
    assert!(p.refusal.is_none() && p.problem.is_none(), "{p:?}");
    // Route by route: not such a branch.
    let mut part = merge("set", &p.seen, theirs.clone());
    if let BranchAsk::Merge { routes, .. } = &mut part {
        *routes = Some(vec![r1.clone()]);
    }
    let e = put_to(&pia, &mut n, "CH", part).unwrap_err();
    assert!(e.contains("merged whole"), "{e}");
    // Merged by the team; the other routes' objects as they were.
    let done = put_to(&pia, &mut n, "CH", merge("set", &p.seen, theirs)).unwrap();
    assert!(matches!(done, Said::Done(_)), "{done:?}");
    let now = model(&url, "CH");
    assert!((now.structures[&s1].1[0] - (p1[0] + 0.5)).abs() < 1e-9);
    let row = |j: &Joined, name: &str| listed(j).into_iter().find(|b| b.name == name).unwrap();
    assert!(row(&ben, "set").state.contains("main has all"));
    let e = plan(&ben, &mut n, "set", Choices::new()).unwrap_err();
    assert!(e.contains("nothing to merge"), "{e}");

    // A protected route: its admin alone merges such a branch.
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
    drop((ben, pia, dan, rosa, olga, boss));
    server.stop();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let ben = rejoin(&server, "ben");
    let rosa = rejoin(&server, "rosa");
    ask(&ben, &mut n, MAIN, make("again", &["rosa"])).unwrap();
    ask(&ben, &mut n, "again", moved(&s2, to(p2, 0.4))).unwrap();
    ask(&ben, &mut n, "again", commit()).unwrap();
    let p = plan(&ben, &mut n, "again", Choices::new()).unwrap();
    let why = p.refusal.unwrap();
    assert!(
        why.contains("is protected") && why.contains("not reviewed"),
        "{why}"
    );
    let e = put_to(&ben, &mut n, "CH", merge("again", &p.seen, Choices::new())).unwrap_err();
    assert_eq!(e, why);
    let p = plan(&rosa, &mut n, "again", Choices::new()).unwrap();
    assert_eq!(p.refusal, None);
    put_to(&rosa, &mut n, "CH", merge("again", &p.seen, Choices::new())).unwrap();
    let now = model(&url, "CH");
    assert!((now.structures[&s2].1[0] - (p2[0] + 0.4)).abs() < 1e-9);
    drop((ben, rosa));
    server.stop();
    drop(cluster);
}
