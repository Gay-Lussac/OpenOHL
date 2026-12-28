// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Protocol 5: a route's results marked up to date for everybody
//! ([`crate::Op::MarkUpToDate`]) — on a shared project's file, and on a
//! network (a throwaway PostgreSQL cluster): who may and who may not, a
//! hidden route answered as a missing one, two people at once, the route
//! changed between the look and the mark, a restart in between.

use ohl_session::Session;
use ohl_session::shared::Seen;

use crate::server::Server;
use crate::tests::{Client, local, project, temp};
use crate::{ClientMsg, Op, ServerMsg};

/// The operation as it goes over the wire: another shape is another
/// protocol.
#[test]
fn the_mark_as_it_goes_over_the_wire() {
    let op = Op::MarkUpToDate {
        route: "R1".into(),
        seen: Seen { since: 7, count: 2 },
    };
    let text = r#"{"op":"mark_up_to_date","route":"R1","seen":{"since":7,"count":2}}"#;
    assert_eq!(serde_json::to_string(&op).unwrap(), text);
    assert_eq!(serde_json::from_str::<Op>(text).unwrap(), op);
    assert_eq!(op.targets(), Some(Vec::new()));
    let told = r#"{"type":"out_of_date","model":"CH","routes":{"R1":{"count":2,"since":7,"notices":[{"seq":9,"user":"ana","what":"T3 moved 0.80 m"}]}}}"#;
    let m: ServerMsg = serde_json::from_str(told).unwrap();
    assert!(
        matches!(&m, ServerMsg::OutOfDate { routes, .. } if routes["R1"].seen()
        == Seen { since: 7, count: 2 })
    );
    assert_eq!(serde_json::to_string(&m).unwrap(), told);
}

/// A program of protocol 4 knows neither: it is told to update before it
/// joins (and one of a later protocol, that the server must be).
#[test]
fn a_program_of_the_protocol_before_is_refused() {
    let dir = temp("mark-old");
    let server = Server::start(&project(&dir), local("abcd2345")).unwrap();
    for (protocol, says) in [
        (crate::PROTOCOL - 1, "update OpenOHL"),
        (crate::PROTOCOL + 1, "the server must be updated"),
    ] {
        let refused = crate::client::join_with(
            &server.invitation_for("bob"),
            "bob",
            ClientMsg::Hello {
                protocol,
                user: "bob".into(),
                code: server.invitation_for("bob").code.clone(),
                plugins: None,
            },
            Some(dir.join("old.ohl")),
            None,
            &Default::default(),
            &mut |_| {},
        )
        .err()
        .unwrap();
        assert!(
            refused.contains(&format!("speaks protocol {protocol}")) && refused.contains(says),
            "{refused}"
        );
    }
    server.stop();
}

/// A shared project: the mark goes in the project and in every copy, by a
/// designer; not by a viewer, not after the route was changed again, not
/// twice; kept over a restart.
#[test]
fn a_route_is_marked_up_to_date_for_everybody_on_a_shared_project() {
    let dir = temp("mark-file");
    let path = project(&dir);
    let route = {
        let s = Session::open(&path).unwrap();
        s.set_user("alice", "vera", ohl_session::Role::Viewer)
            .unwrap();
        let route = s.line().routes[0].id.clone();
        s.mark_stale("alice", std::slice::from_ref(&route), "T3 moved 0.80 m")
            .unwrap();
        s.checkpoint().unwrap();
        route
    };
    let server = Server::start(&path, local("abcd2345")).unwrap();
    let join = |server: &Server, u: &str| Client::join(&server.invitation_for(u), u, &dir).unwrap();
    let (mut alice, mut bob, mut vera) = (
        join(&server, "alice"),
        join(&server, "bob"),
        join(&server, "vera"),
    );
    // Each copy says it, as it was looked at.
    let seen = bob.replica.stale_routes().unwrap()[&route].seen();
    let mark = |seen: Seen| Op::MarkUpToDate {
        route: route.clone(),
        seen,
    };
    let e = vera.request(mark(seen)).unwrap_err();
    assert!(e.contains("vera"), "{e}");
    // Looked at before the last change: it stays.
    let before = Seen {
        count: seen.count + 1,
        ..seen
    };
    let e = bob.request(mark(before)).unwrap_err();
    assert!(
        e.contains("changed again since you looked (T3 moved 0.80 m by alice)"),
        "{e}"
    );
    let e = bob
        .request(Op::MarkUpToDate {
            route: "nowhere".into(),
            seen,
        })
        .unwrap_err();
    assert!(e.contains("route nowhere is not out of date"), "{e}");
    assert!(alice.replica.stale_routes().unwrap().contains_key(&route));
    // Marked: in every copy, no log entry, no longer there for the next.
    let last = alice.replica.last_seq().unwrap();
    assert_eq!(
        bob.request(mark(seen)).unwrap(),
        format!("route {route} marked up to date")
    );
    let marked = |m: &ServerMsg| {
        matches!(
            m,
            ServerMsg::Applied {
                op: Op::MarkUpToDate { .. },
                seq: None,
                ..
            }
        )
    };
    alice.pump(marked);
    vera.pump(marked);
    for c in [&alice, &bob, &vera] {
        assert!(c.replica.stale_routes().unwrap().is_empty());
        assert_eq!(c.replica.last_seq().unwrap(), last);
    }
    let e = alice.request(mark(seen)).unwrap_err();
    assert!(e.contains("is not out of date (any more)"), "{e}");
    drop((alice, bob, vera));
    server.stop();
    // After a restart: the project says it, and who joins.
    let server = Server::start(&path, local("abcd2345")).unwrap();
    let bob = join(&server, "bob");
    assert!(bob.replica.stale_routes().unwrap().is_empty());
    drop(bob);
    server.stop();
    // Main protected: its admin only (a designer changes it by a review).
    {
        let mut s = Session::open(&path).unwrap();
        s.commit("alice", "first").unwrap();
        s.protect_branch("alice", ohl_session::versions::MAIN, true)
            .unwrap();
        s.mark_stale("alice", std::slice::from_ref(&route), "T3 moved 0.80 m")
            .unwrap();
        s.checkpoint().unwrap();
        let seen = s.stale_routes().unwrap()[&route].seen();
        assert!(crate::execute(&mut s, "bob", "main", &mark(seen)).is_err());
        crate::execute(&mut s, "alice", "main", &mark(seen)).unwrap();
        // A designer whose grants name objects: not the whole route.
        s.protect_branch("alice", ohl_session::versions::MAIN, false)
            .unwrap();
        s.mark_stale("alice", std::slice::from_ref(&route), "T3 moved 0.80 m")
            .unwrap();
        let grant: ohl_session::collab::Grant =
            serde_json::from_str(r#"{"subject":"bob","objects":["T1"]}"#).unwrap();
        crate::execute(&mut s, "alice", "main", &Op::Grant { grant }).unwrap();
        let seen = s.stale_routes().unwrap()[&route].seen();
        let e = crate::execute(&mut s, "bob", "main", &mark(seen))
            .unwrap_err()
            .to_string();
        assert!(e.contains("may edit only some objects"), "{e}");
        assert!(s.stale_routes().unwrap().contains_key(&route));
    }
}

#[cfg(feature = "network")]
mod on_a_network {
    use std::collections::BTreeMap;
    use std::path::Path;

    use ohl_session::rights::{HIDDEN_REFUSAL, Scope};
    use ohl_session::working_set::{Pick, WorkingSetSpec};
    use ohl_store_pg::Network;
    use ohl_store_pg::rights::RightsCommand as R;

    use super::*;
    use crate::client::{Joined, NetJoin, join_network, out_of_date, take_out_of_date};
    use crate::network_tests::{add_user, local, moved, net_options};
    use crate::rights_tests::pump;
    use crate::routes_tests::{admin, give, model, one_model, route_scope};

    /// A connection and what it was told last of the routes out of date.
    struct Net {
        j: Joined,
        next: u64,
        told: Option<BTreeMap<String, ohl_session::shared::Stale>>,
    }

    impl Net {
        fn join(server: &Server, who: &str, route: Option<&str>, dir: &Path) -> Net {
            let options = NetJoin {
                working_set: route.map(|r| WorkingSetSpec {
                    name: String::new(),
                    model: "CH".into(),
                    picks: vec![Pick::Route { route: r.into() }],
                }),
                file: route.map(|_| dir.join(format!("{who}.ohl"))),
                ..NetJoin::default()
            };
            let j = join_network(&server.invitation_for(who), who, &options, &mut |_| {}).unwrap();
            Net {
                j,
                next: 0,
                told: None,
            }
        }

        fn take(&mut self, got: &[ServerMsg]) {
            for m in got {
                if let ServerMsg::OutOfDate { routes, .. } = m {
                    self.told = Some(routes.clone());
                }
            }
        }

        fn ask(&mut self, op: Op, line: &str) -> Result<String, String> {
            self.next += 1;
            let id = self.next;
            self.j
                .link
                .send(ClientMsg::RequestOn {
                    id,
                    model: "CH".into(),
                    op,
                    line: line.into(),
                })
                .unwrap();
            let got = pump(
                &self.j,
                &mut Vec::new(),
                |m| matches!(m, ServerMsg::Response { id: i, .. } if *i == id),
            );
            self.take(&got);
            match got.last() {
                Some(ServerMsg::Response { result, .. }) => result.clone(),
                other => Err(format!("no answer: {other:?}")),
            }
        }

        fn mark(&mut self, route: &str, seen: Seen) -> Result<String, String> {
            self.ask(
                Op::MarkUpToDate {
                    route: route.into(),
                    seen,
                },
                "main",
            )
        }

        /// What it is told next of the routes out of date.
        fn told_next(&mut self) -> BTreeMap<String, ohl_session::shared::Stale> {
            let got = pump(&self.j, &mut Vec::new(), |m| {
                matches!(m, ServerMsg::OutOfDate { .. })
            });
            self.take(&got);
            self.told.clone().unwrap()
        }

        /// Everything already on its way, taken.
        fn settle(&mut self) {
            let _ = self.ask(Op::Undo, "main");
        }
    }

    fn marks(url: &str) -> BTreeMap<String, ohl_session::shared::Stale> {
        let net = Network::connect(url).unwrap();
        Session::open_on(Box::new(net.store("CH").unwrap()), "CH")
            .unwrap()
            .stale_routes()
            .unwrap()
    }

    fn audited(url: &str, action: &str) -> Vec<Vec<String>> {
        Network::connect(url)
            .unwrap()
            .audit_rows()
            .unwrap()
            .into_iter()
            .filter(|r| r[2] == action)
            .map(|r| r.to_vec())
            .collect()
    }

    #[test]
    fn a_route_is_marked_up_to_date_for_everybody_on_a_network() {
        let Some((cluster, url)) = one_model("mark", 300) else {
            return;
        };
        let dir = cluster.scratch().join("mark");
        std::fs::create_dir_all(&dir).unwrap();
        let m = model(&url, "CH");
        let (tower, on, at) = m
            .structures
            .iter()
            .find(|(_, (r, _))| r.len() == 2)
            .map(|(id, (r, p))| (id.clone(), r.clone(), *p))
            .expect("a tower on two routes");
        let (mine, theirs) = (on[0].clone(), on[1].clone());
        let third = (m.routes.iter())
            .find(|r| !on.contains(r))
            .expect("a third route")
            .clone();
        {
            let net = Network::connect(&url).unwrap();
            // ana moves the tower as a designer of the first route, seeing
            // the line; ben designs the second, gus is its route admin, eva
            // sees it only, tom designs a third route and sees nothing of
            // the second, lib looks after the cable library.
            add_user(&net, "ana", "designer", route_scope(&mine));
            add_user(&net, "ben", "designer", route_scope(&theirs));
            add_user(&net, "gus", "route_admin", route_scope(&theirs));
            add_user(&net, "eva", "viewer", route_scope(&theirs));
            add_user(&net, "tom", "designer", route_scope(&third));
            let cables = Scope {
                library_kind: Some("cables".into()),
                ..Scope::default()
            };
            add_user(&net, "lib", "library_maintainer", cables);
        }
        give(&url, "ana", "viewer", Scope::line("CH"));
        let start = || Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
        let server = start();
        let mut ana = Net::join(&server, "ana", None, &dir);
        let mut ben = Net::join(&server, "ben", Some(&theirs), &dir);
        let mut eva = Net::join(&server, "eva", Some(&theirs), &dir);
        let mut tom = Net::join(&server, "tom", None, &dir);
        let mut lib = Net::join(&server, "lib", None, &dir);
        let mut boss = Net::join(&server, "admin", None, &dir);

        // Moved: who works on the other route is told, with the reason.
        ana.ask(moved(&tower, [at[0] + 0.3, at[1], at[2]]), "main")
            .unwrap();
        let first = ben.told_next();
        assert_eq!(first.keys().collect::<Vec<_>>(), [&theirs]);
        assert_eq!(first[&theirs].notices.len(), 1);
        assert_eq!(first[&theirs].seen(), marks(&url)[&theirs].seen());
        assert_eq!(eva.told_next(), first);
        let seen = first[&theirs].seen();

        // Who may not: a hidden route and a missing one in the same words,
        // to a route admin's or a designer's of another route.
        let hidden = tom.mark(&theirs, seen).unwrap_err();
        assert!(hidden.contains(HIDDEN_REFUSAL), "{hidden}");
        assert_eq!(hidden, tom.mark("nowhere", seen).unwrap_err());
        // Nor from another branch's name, nor by guessing the mark.
        let op = Op::MarkUpToDate {
            route: theirs.clone(),
            seen: Seen { since: 0, count: 0 },
        };
        assert_eq!(hidden, tom.ask(op, "elsewhere").unwrap_err());
        for (who, says) in [
            (&mut eva, "eva may not mark route"),
            (&mut ana, "ana may not mark route"),
        ] {
            let e = who.mark(&theirs, seen).unwrap_err();
            assert!(
                e.contains(says) && e.contains("edits the whole route"),
                "{e}"
            );
        }
        assert!(lib.mark(&theirs, seen).is_err());
        assert!(
            boss.mark("nowhere", seen)
                .unwrap_err()
                .contains(HIDDEN_REFUSAL)
        );
        assert_eq!(marks(&url)[&theirs].seen(), seen);
        assert!(audited(&url, "mark_up_to_date").is_empty());

        // Changed between the look and the mark: it stays, with what came.
        ana.ask(moved(&tower, [at[0] + 0.7, at[1], at[2]]), "main")
            .unwrap();
        let e = ben.mark(&theirs, seen).unwrap_err();
        assert!(
            e.contains("changed again since you looked") && e.contains("by ana"),
            "{e}"
        );
        // (Told of the change before the answer.)
        let now = ben.told.clone().unwrap()[&theirs].seen();
        assert_eq!((now.since, now.count), (seen.since, seen.count + 1));
        assert_eq!(marks(&url)[&theirs].seen(), now);

        // A restart in between: told at the join again; the look before it
        // still holds.
        drop((ana, ben, eva, tom, lib, boss));
        server.stop();
        let server = start();
        let mut ana = Net::join(&server, "ana", None, &dir);
        let mut ben = Net::join(&server, "ben", Some(&theirs), &dir);
        let mut gus = Net::join(&server, "gus", Some(&theirs), &dir);
        assert_eq!(ben.told_next()[&theirs].seen(), now);
        assert_eq!(gus.told_next()[&theirs].seen(), now);

        // Two at once: one of them marks it, the other is told it is done.
        let op = Op::MarkUpToDate {
            route: theirs.clone(),
            seen: now,
        };
        for (k, c) in [&ben, &gus].into_iter().enumerate() {
            c.j.link
                .send(ClientMsg::RequestOn {
                    id: 900 + k as u64,
                    model: "CH".into(),
                    op: op.clone(),
                    line: "main".into(),
                })
                .unwrap();
        }
        let mut answers = Vec::new();
        for c in [&mut ben, &mut gus] {
            let got = pump(
                &c.j,
                &mut Vec::new(),
                |m| matches!(m, ServerMsg::Response { id, .. } if *id >= 900),
            );
            c.take(&got);
            let Some(ServerMsg::Response { result, .. }) = got.last() else {
                unreachable!()
            };
            answers.push(result.clone());
        }
        assert_eq!(
            answers.iter().filter(|a| a.is_ok()).count(),
            1,
            "{answers:?}"
        );
        let other = answers.iter().find_map(|a| a.clone().err()).unwrap();
        assert!(other.contains("is not out of date (any more)"), "{other}");
        for c in [&mut ben, &mut gus] {
            c.settle();
            assert_eq!(c.told, Some(BTreeMap::new()));
        }
        assert!(marks(&url).is_empty());
        let rows = audited(&url, "mark_up_to_date");
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0][3], format!("CH/{theirs}"));
        assert!(
            rows[0][4].starts_with("results marked up to date: 2 change(s) since log entry"),
            "{rows:?}"
        );

        // A protected route: its route admin, not its designer.
        ana.ask(moved(&tower, [at[0] + 0.9, at[1], at[2]]), "main")
            .unwrap();
        let again = ben.told_next()[&theirs].seen();
        assert_eq!(again.count, 1);
        admin(
            &url,
            "admin",
            R::SetRoute {
                route: theirs.clone(),
                built: None,
                protected: Some(true),
                owner_group: None,
            },
        )
        .unwrap();
        let e = ben.mark(&theirs, again).unwrap_err();
        assert!(
            e.contains("is protected: its route admin marks it up to date"),
            "{e}"
        );
        gus.mark(&theirs, again).unwrap();
        assert!(marks(&url).is_empty());
        server.stop();
    }

    /// On the synthetic country (12 000 pylons), 50 users of one route
    /// each: what telling their working sets costs the authority, at a
    /// join, at an edit that marks a route and at one that marks none, with
    /// 1, 100 and 1 000 routes out of date (20 notices each; the country
    /// has fewer routes: the rest are invented ids). By hand.
    #[test]
    #[ignore = "a measurement, in release"]
    fn what_telling_fifty_working_sets_costs() {
        const USERS: usize = 50;
        for (each, name) in [(1, "tell-one"), (20, "tell-twenty")] {
            let Some((cluster, url)) = one_model(name, 12_000) else {
                return;
            };
            let dir = cluster.scratch().join("tell");
            std::fs::create_dir_all(&dir).unwrap();
            let m = model(&url, "CH");
            // u0's route has a tower shared with another user's.
            let (shared, on, at) = m
                .structures
                .iter()
                .find(|(_, (r, _))| r.len() == 2)
                .map(|(id, (r, p))| (id.clone(), r.clone(), *p))
                .unwrap();
            let (own, at_own) = m
                .structures
                .iter()
                .find(|(_, (r, _))| *r == [on[0].clone()])
                .map(|(id, (_, p))| (id.clone(), *p))
                .unwrap();
            let mut routes = vec![on[0].clone(), on[1].clone()];
            routes.extend(m.routes.iter().filter(|r| !on.contains(r)).cloned());
            let of = |u: usize| -> Vec<String> {
                (0..each)
                    .map(|k| routes[(u + k * 7) % routes.len()].clone())
                    .collect()
            };
            {
                let net = Network::connect(&url).unwrap();
                for u in 0..USERS {
                    let mine = of(u);
                    add_user(&net, &format!("u{u}"), "designer", route_scope(&mine[0]));
                    for r in &mine[1..] {
                        give(&url, &format!("u{u}"), "designer", route_scope(r));
                    }
                }
            }
            for marked in [1usize, 100, 1000] {
                {
                    let net = Network::connect_writer(&url).unwrap();
                    let s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
                    for r in s.stale_routes().unwrap().keys() {
                        s.take_mark_off(r).unwrap();
                    }
                    // (Not u0's and u1's own first: marked by the edit.)
                    let ids: Vec<String> = routes[2..]
                        .iter()
                        .cloned()
                        .chain((0..).map(|k| format!("R-{k}")))
                        .take(marked)
                        .collect();
                    for _ in 0..20 {
                        s.mark_stale("admin", &ids, &format!("{shared} moved 0.80 m"))
                            .unwrap();
                    }
                }
                cluster.wait_for_locks_gone("net");
                let mut o = local("abcd2345");
                o.max_per_address = 1000;
                let server = Server::start_network(o, net_options(&url)).unwrap();
                let stats = || -> serde_json::Value {
                    serde_json::from_str(&server.probe(crate::network::Probe::Stats).unwrap())
                        .unwrap()
                };
                let of_stat = |s: &serde_json::Value, k: &str| -> Vec<f64> {
                    (s[k].as_array().unwrap().iter())
                        .map(|x| x.as_f64().unwrap())
                        .collect()
                };
                let mut all: Vec<Net> = (0..USERS)
                    .map(|u| {
                        let spec = WorkingSetSpec {
                            name: String::new(),
                            model: "CH".into(),
                            picks: (of(u).into_iter())
                                .map(|route| Pick::Route { route })
                                .collect(),
                        };
                        let who = format!("u{u}");
                        let how = NetJoin {
                            working_set: Some(spec),
                            file: Some(dir.join(format!("{who}.ohl"))),
                            ..NetJoin::default()
                        };
                        let j = join_network(&server.invitation_for(&who), &who, &how, &mut |_| {})
                            .unwrap();
                        Net {
                            j,
                            next: 0,
                            told: None,
                        }
                    })
                    .collect();
                let joins = of_stat(&stats(), "told_us");
                let summary = |v: &[f64]| {
                    let mut v = v.to_vec();
                    v.sort_by(f64::total_cmp);
                    format!("{:.0} / {:.0} µs", v[v.len() / 2], v[v.len() - 1])
                };
                println!(
                    "{each} route(s) a set, {marked} out of date: join first {:.0} µs, the \
                     others (median / largest) {}",
                    joins[0],
                    summary(&joins[1..])
                );
                let mut step = 0.0;
                for (sets, what, id, p) in [
                    (USERS, "none", &own, at_own),
                    (USERS, "one", &shared, at),
                    (1, "none", &own, at_own),
                ] {
                    all.truncate(sets);
                    while stats()["clients"].as_u64().unwrap() > sets as u64 {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    let before = stats();
                    let mut asked = Vec::new();
                    for _ in 0..15 {
                        step += 0.01;
                        let op = moved(id, [p[0] + step, p[1], p[2]]);
                        let t = std::time::Instant::now();
                        all[0].ask(op, "main").unwrap();
                        asked.push(t.elapsed().as_secs_f64() * 1e6);
                    }
                    let after = stats();
                    let new = |k: &str, by: f64| {
                        let had = of_stat(&before, k).len();
                        let v: Vec<f64> =
                            of_stat(&after, k)[had..].iter().map(|x| x * by).collect();
                        assert_eq!(v.len(), 15, "{k}");
                        v
                    };
                    let sets_again = new("rows_sets", 1.0);
                    println!(
                        "  {sets} joined, an edit marking {what}: told {}, the whole edit {}, \
                         of it the rows {} ({} sets worked out again), seen by its user {}",
                        summary(&new("told_us", 1.0)),
                        summary(&new("applied_ms", 1e3)),
                        summary(&new("rows_ms", 1e3)),
                        sets_again.iter().fold(0.0f64, |a, b| a.max(*b)),
                        summary(&asked)
                    );
                }
                drop(all);
                server.stop();
            }
        }
    }

    /// What a copy holds of what it was told, apart from its own marks.
    #[test]
    fn a_copy_keeps_the_servers_marks_apart_from_its_own() {
        let dir = temp("mark-copy");
        let s = Session::open(&project(&dir)).unwrap();
        let route = s.line().routes[0].id.clone();
        s.mark_stale("bob", std::slice::from_ref(&route), "network check: moved")
            .unwrap();
        let told = s.stale_routes().unwrap();
        s.clear_stale("bob", &route).unwrap();
        assert!(out_of_date(&s).is_empty());
        take_out_of_date(&s, &told).unwrap();
        assert_eq!(out_of_date(&s), told);
        assert!(s.stale_routes().unwrap().is_empty());
        take_out_of_date(&s, &BTreeMap::new()).unwrap();
        assert!(out_of_date(&s).is_empty());
    }
}
