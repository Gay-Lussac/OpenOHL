// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The working sets joined, fed after each change only as far as it
//! reaches ([`crate::network`]): members of different rights with their
//! sets on one synthetic country, random edits of every kind by an admin —
//! moves, objects added and deleted, a structure put on another route, a
//! section over two routes, settings, library files, undone and done
//! again, a branch merged, rights changed. In debug builds (these tests)
//! the server compares, after each change, every set, the users of its
//! structures and the rows sent with the same worked out whole, and
//! refuses the change where they differ; here none may be refused so, no
//! row may come of an object its user may not see, and each replica must
//! hold what the server's model does. Without PostgreSQL's binaries the
//! test says so and passes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ohl_session::rights::{Permission, Placement, Scope, Target};
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::rights::{DbResolve, RightsCommand as R};

use crate::client::{Joined, NetJoin, join_network, take_rows};
use crate::network_tests::{add_user, local, moved, net_options};
use crate::rights_tests::pump;
use crate::routes_tests::{admin, give, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// A member with a working set: the connection and its replica.
struct Member {
    who: &'static str,
    picks: Vec<Pick>,
    j: Joined,
    replica: Session,
    /// Objects of its set its user could not see at some time since it
    /// joined: their rows are not sent then (a copy keeps such an object
    /// as its user last saw it, until it changes while they see it).
    hidden: BTreeSet<(Kind, String)>,
}

fn join(server: &Server, who: &'static str, picks: Vec<Pick>, dir: &Path) -> Member {
    try_join(server, who, picks, dir).unwrap_or_else(|e| panic!("{who}: {e}"))
}

fn try_join(
    server: &Server,
    who: &'static str,
    picks: Vec<Pick>,
    dir: &Path,
) -> Result<Member, String> {
    let file = dir.join(format!("{who}.ohl"));
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", file.display())).ok();
    }
    let options = NetJoin {
        working_set: Some(WorkingSetSpec {
            name: String::new(),
            model: "CH".into(),
            picks: picks.clone(),
        }),
        file: Some(file.clone()),
        ..NetJoin::default()
    };
    let j = join_network(&server.invitation_for(who), who, &options, &mut |_| {})?;
    Ok(Member {
        who,
        picks,
        j,
        replica: Session::open(&file).unwrap(),
        hidden: BTreeSet::new(),
    })
}

/// `op` by the admin; its answer. An answer that the server failed inside
/// is a difference its own comparison found (said in its log).
fn ask(j: &Joined, n: &mut u64, line: &str, op: Op) -> Result<String, String> {
    *n += 1;
    let id = *n;
    let said = format!("{op:?}");
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: "CH".into(),
            op,
            line: line.into(),
        })
        .unwrap();
    let got = pump(
        j,
        &mut Vec::new(),
        |m| matches!(m, ServerMsg::Response { id: i, .. } if *i == id),
    );
    let Some(ServerMsg::Response { result, .. }) = got.last() else {
        unreachable!()
    };
    if let Err(e) = result {
        assert!(!e.contains("internal error"), "{said}: {e}");
    }
    result.clone()
}

/// Everything sent up to the network's position now taken by each member:
/// no row of an object its user may not see, and its replica what the
/// server's model holds of its set (what was always seen of it).
fn settle(url: &str, members: &mut [Member], at: &str) -> usize {
    let net = Network::connect(url).unwrap();
    let (seq, step) = net.position().unwrap();
    let now = crate::Position {
        seq,
        step: step as u32,
    };
    let mut s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
    let mut sent = 0;
    for m in members {
        let got = pump(
            &m.j,
            &mut Vec::new(),
            |x| matches!(x, ServerMsg::Heartbeat { at: h, .. } if *h >= now),
        );
        let rights = net.rights().unwrap().compile(m.who, &DbResolve(&net));
        let mut may_see = |k: Kind, id: &str| {
            let routes: Vec<String> = (s.object_routes(&[(k, id.to_owned())]))
                .remove(0)
                .into_iter()
                .collect();
            let bounds = s.spatial_entry(k, id).map(|e| e.bounds);
            rights.allows(
                Permission::See,
                &Target::object(
                    "CH",
                    k,
                    id,
                    Placement {
                        bounds,
                        routes: &routes,
                    },
                ),
            )
        };
        for r in got.iter() {
            let ServerMsg::Rows(r) = r else { continue };
            sent += 1;
            for p in &r.rows.puts {
                assert!(
                    may_see(p.kind, &p.id),
                    "{at}: {} is sent {:?} {}, hidden from them",
                    m.who,
                    p.kind,
                    p.id
                );
            }
            take_rows(&mut m.replica, m.who, r).unwrap();
        }
        let e = s.extent_within(
            &m.picks,
            if m.who == "vera" {
                ohl_session::working_set::PERIMETER_M
            } else {
                0.0
            },
        );
        let mut may = |k: &(Kind, String)| {
            let routes: Vec<String> = (s.object_routes(std::slice::from_ref(k)))
                .remove(0)
                .into_iter()
                .collect();
            let bounds = s.spatial_entry(k.0, &k.1).map(|e| e.bounds);
            rights.allows(
                Permission::See,
                &Target::object(
                    "CH",
                    k.0,
                    &k.1,
                    Placement {
                        bounds,
                        routes: &routes,
                    },
                ),
            )
        };
        let seen: BTreeSet<(Kind, String)> = e.keep.iter().filter(|k| may(k)).cloned().collect();
        m.hidden.extend(e.keep.difference(&seen).cloned());
        let truth: BTreeMap<_, _> = (s.held().into_iter())
            .filter(|(k, _)| seen.contains(k))
            .collect();
        let held = m.replica.held();
        if matches!(m.who, "vera" | "rosa" | "tina") {
            let said: Vec<String> = (truth.keys().chain(held.keys()))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter(|k| truth.get(k) != held.get(k) && !m.hidden.contains(k))
                .map(|k| {
                    let what = match (truth.contains_key(k), held.contains_key(k)) {
                        (true, true) => "is old",
                        (true, false) => "is missing",
                        _ => "should not be there",
                    };
                    format!(
                        "{:?} {} {what} (on {:?}, given {:?}, in the set {})",
                        k.0,
                        k.1,
                        s.object_routes(std::slice::from_ref(k)).remove(0),
                        s.line().structure(&k.1).map(|x| x.routes.clone()),
                        e.keep.contains(k)
                    )
                })
                .collect();
            assert!(said.is_empty(), "{at}: {}'s replica: {said:?}", m.who);
        }
    }
    sent
}

#[test]
fn sets_are_fed_as_if_worked_out_whole_whatever_the_rights() {
    let Some((cluster, url)) = one_model("feed", 240) else {
        return;
    };
    let dir = cluster.scratch().join("feed");
    std::fs::create_dir_all(&dir).unwrap();
    let open = || {
        let net = Network::connect(&url).unwrap();
        Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap()
    };
    let mut s = open();
    let line = s.line().clone();
    let keys: Vec<(Kind, String)> = (line.structures.iter())
        .map(|x| (Kind::Structure, x.id.clone()))
        .collect();
    let on: Vec<BTreeSet<String>> = s.object_routes(&keys);
    let (shared, two) = (keys.iter().zip(&on))
        .find(|(_, r)| r.len() == 2)
        .map(|((_, id), r)| (id.clone(), r.iter().cloned().collect::<Vec<_>>()))
        .expect("a tower on two routes");
    let route = |r: &str| Pick::Route { route: r.into() };
    // A whole tension section of the first route: a part of it.
    let d = s.route_detail(&two[0]).unwrap();
    let ids: Vec<String> = d.structures.iter().map(|x| x.id.clone()).collect();
    let (from, to) = (ids[0].clone(), ids[ids.len() - 1].clone());
    let own = ids.iter().find(|x| **x != shared).unwrap().clone();
    let far = (keys.iter().zip(&on))
        .find(|(_, r)| r.iter().all(|r| !two.contains(r)))
        .map(|((_, id), _)| id.clone())
        .expect("a structure of another route");
    let b = s
        .extent_within(&[route(&two[0])], 0.0)
        .summary
        .bounds
        .unwrap();
    {
        let net = Network::connect(&url).unwrap();
        // vera sees everything; rosa designs the first route, tina both,
        // paul a part of the first (its ends given), rita a region around
        // it, dan the line but one structure of another route.
        add_user(&net, "vera", "viewer", Scope::line("CH"));
        add_user(&net, "rosa", "designer", route_scope(&two[0]));
        add_user(&net, "tina", "designer", route_scope(&two[0]));
        add_user(
            &net,
            "paul",
            "designer",
            Scope {
                route: Some(two[0].clone()),
                from_structure: Some(from.clone()),
                to_structure: Some(to.clone()),
                ..Scope::default()
            },
        );
        let g = 3000.0;
        add_user(
            &net,
            "rita",
            "viewer",
            Scope {
                region: Some(vec![
                    [b[0] - g, b[1] - g],
                    [b[2] + g, b[1] - g],
                    [b[2] + g, b[3] + g],
                    [b[0] - g, b[3] + g],
                ]),
                ..Scope::default()
            },
        );
        add_user(&net, "dan", "viewer", Scope::line("CH"));
    }
    give(&url, "tina", "designer", route_scope(&two[1]));
    // (paul sees the whole route, and designs its part.)
    give(&url, "paul", "viewer", route_scope(&two[0]));
    admin(
        &url,
        "admin",
        R::Assign {
            subject: ohl_session::rights::Subject::User("dan".into()),
            role: None,
            deny: true,
            scope: Scope {
                object: Some(far),
                ..Scope::default()
            },
            note: String::new(),
        },
    )
    .unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let boss = join_network(
        &server.invitation_for("admin"),
        "admin",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    // paul: the first part of the route he may have (one whose sections
    // reach no other route).
    let paul = (0..ids.len())
        .flat_map(|a| [(a, a + 3), (a, a + 1)])
        .filter(|(_, b)| *b < ids.len())
        .find_map(|(a, b)| {
            let part = Pick::Structures {
                route: two[0].clone(),
                from: ids[a].clone(),
                to: ids[b].clone(),
            };
            try_join(&server, "paul", vec![part], &dir).ok()
        })
        .expect("a part of the route paul may have");
    let mut members = vec![
        join(&server, "vera", vec![route(&two[0])], &dir),
        join(&server, "rosa", vec![route(&two[0])], &dir),
        join(&server, "tina", vec![route(&two[0]), route(&two[1])], &dir),
        paul,
        join(&server, "rita", vec![route(&two[0])], &dir),
        join(&server, "dan", vec![route(&two[0])], &dir),
    ];
    let mut n = 0;
    let mut r = Rng(0x5eed_1234);
    let put = |kind: Kind, id: &str, value: serde_json::Value| Op::Do {
        command: Command::Put {
            kind,
            id: id.into(),
            value,
            ord: None,
        },
    };
    let mut done: BTreeMap<&str, usize> = BTreeMap::new();
    let mut sent = 0;
    for step in 0..45usize {
        let now = open();
        let line = now.line().clone();
        let near: Vec<&ohl_line::Structure> = (line.structures.iter())
            .filter(|x| ids.contains(&x.id) || x.id.starts_with("NEW"))
            .collect();
        let Some(any) = near.get(r.below(near.len())) else {
            break;
        };
        let by = [0.01, 0.5, 4.0, 90.0][r.below(4)];
        let p = any.position;
        // Every kind in turn, the ordinary ones oftener.
        let (what, op) = match step % 15 {
            0 => {
                let p = line.structure(&shared).map_or(p, |x| x.position);
                (
                    "a shared tower moved",
                    moved(&shared, [p[0] + by, p[1], p[2]]),
                )
            }
            1 => {
                let mut x = (*any).clone();
                x.id = format!("NEW{step}");
                x.position = [p[0] + 60.0, p[1] + 20.0, p[2]];
                let v = serde_json::to_value(&x).unwrap();
                ("a structure added", put(Kind::Structure, &x.id, v))
            }
            2 => {
                let mut x = (*any).clone();
                x.routes = vec![two[r.below(2)].clone()];
                let v = serde_json::to_value(&x).unwrap();
                ("a structure's routes", put(Kind::Structure, &x.id, v))
            }
            3 => {
                let mut x = line.sections[r.below(line.sections.len())].clone();
                x.id = format!("NEWS{step}");
                x.span_points.clear();
                // (Every other one ends at the shared tower: on two routes.)
                if step % 2 == 0
                    && let Some(q) = x.points.last_mut()
                {
                    q.structure.clone_from(&shared);
                }
                let v = serde_json::to_value(&x).unwrap();
                ("a section added", put(Kind::Section, &x.id, v))
            }
            4 => ("undone", Op::Undo),
            5 => ("done again", Op::Redo),
            6 => {
                let made: Vec<(Kind, String)> = (line.sections.iter())
                    .map(|x| (Kind::Section, x.id.clone()))
                    .chain((line.structures.iter()).map(|x| (Kind::Structure, x.id.clone())))
                    .filter(|(_, id)| id.starts_with("NEW"))
                    .collect();
                match made.get(r.below(made.len())) {
                    Some((kind, id)) => (
                        "deleted",
                        Op::Do {
                            command: Command::Delete {
                                kind: *kind,
                                id: id.clone(),
                                confirm: true,
                            },
                        },
                    ),
                    None => ("undone", Op::Undo),
                }
            }
            7 => (
                "a library file",
                Op::PutLibrary {
                    kind: "weather".into(),
                    name: format!("extra{}.ohlwc", r.below(2)),
                    text: format!("# test {step}\n"),
                },
            ),
            8 => {
                let id = format!("NEWC{}", r.below(2));
                (
                    "a system",
                    put(
                        Kind::System,
                        &id,
                        serde_json::json!({
                            "id": id,
                            "name": format!("system {step}"),
                            "voltage_kv": 110.0,
                            "phases": [{ "label": "L1" }],
                        }),
                    ),
                )
            }
            9 => {
                let mut x = line.routes[r.below(line.routes.len())].clone();
                x.name = format!("renamed at {step}");
                let v = serde_json::to_value(&x).unwrap();
                ("a route renamed", put(Kind::Route, &x.id, v))
            }
            10 => {
                // A branch, an edit on it, merged into main.
                let name = format!("b{step}");
                let made = ask(
                    &boss,
                    &mut n,
                    "main",
                    Op::CreateLine {
                        name: name.clone(),
                        from: "main".into(),
                    },
                );
                if made.is_ok() {
                    ask(&boss, &mut n, &name, moved(&own, [p[0] + by, p[1], p[2]])).ok();
                    ask(
                        &boss,
                        &mut n,
                        &name,
                        Op::Commit {
                            message: "on it".into(),
                        },
                    )
                    .ok();
                }
                (
                    "a branch merged",
                    Op::Merge {
                        other: name,
                        message: None,
                        choices: Default::default(),
                    },
                )
            }
            _ => ("moved", moved(&any.id, [p[0] + by, p[1] - by, p[2]])),
        };
        if ask(&boss, &mut n, "main", op).is_ok() {
            *done.entry(what).or_default() += 1;
        }
        sent += settle(&url, &mut members, &format!("step {step}, {what}"));
        // Rights changed: she is let go; joined again, the same holds.
        if step == 30 {
            admin(
                &url,
                "admin",
                R::Assign {
                    subject: ohl_session::rights::Subject::User("tina".into()),
                    role: Some("viewer".into()),
                    deny: false,
                    scope: Scope::line("CH"),
                    note: String::new(),
                },
            )
            .unwrap();
            ask(&boss, &mut n, "main", moved(&own, p)).ok();
            let i = members.iter().position(|m| m.who == "tina").unwrap();
            let gone = members.remove(i);
            drop(gone);
            let started = std::time::Instant::now();
            while server.peers().iter().any(|p| p.user == "tina") {
                assert!(started.elapsed() < crate::tests::WAIT);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            // (She sees everything now: a perimeter with her set.)
            drop(join(&server, "tina", vec![route(&two[1])], &dir));
        }
    }
    println!("{done:?}, {sent} sets sent rows");
    for what in [
        "moved",
        "a shared tower moved",
        "a structure added",
        "a structure's routes",
        "a section added",
        "deleted",
        "undone",
        "a library file",
        "a system",
        "a route renamed",
        "a branch merged",
    ] {
        assert!(done.contains_key(what), "none applied: {what} ({done:?})");
    }
    assert!(sent > 50, "{sent}");
    drop(members);
    drop(boss);
    server.stop();
}

/// On the synthetic country (12 000 pylons), 50 users with a working set
/// joined — of 1 and of 20 routes each; every other user a designer of
/// their routes, the others seeing the whole line (their sets with a
/// perimeter) —: what edits of several kinds hold the answering thread
/// for, how many sets they touch and how many are worked out again whole,
/// and when a change has come to another user with the same routes, and is
/// in their replica. By hand.
#[test]
#[ignore = "a measurement, in release"]
fn what_feeding_fifty_working_sets_costs() {
    use std::time::Instant;
    const USERS: usize = 50;
    const TIMES: usize = 11;
    // Who sees only their own routes has no perimeter around their set (it
    // would show others'); half of the members see the whole line, or none.
    for (each, some_see_all, name) in [
        (20usize, false, "feed-own"),
        (1, true, "feed-one"),
        (20, true, "feed-twenty"),
    ] {
        let Some((cluster, url)) = one_model(name, 12_000) else {
            return;
        };
        let dir = cluster.scratch().join("feed");
        std::fs::create_dir_all(&dir).unwrap();
        let m = crate::routes_tests::model(&url, "CH");
        let (shared, (on, at)) = (m.structures.iter())
            .find(|(_, (r, _))| r.len() == 2)
            .map(|(id, x)| (id.clone(), x.clone()))
            .unwrap();
        let (own, at_own) = (m.structures.iter())
            .find(|(_, (r, _))| *r == [on[0].clone()])
            .map(|(id, (_, p))| (id.clone(), *p))
            .unwrap();
        let mut routes = on.clone();
        routes.extend(m.routes.iter().filter(|r| !on.contains(r)).cloned());
        // (The last user has the first one's routes: the other screen.)
        let of = |u: usize| -> Vec<String> {
            let u = u % (USERS - 1);
            (0..each)
                .map(|k| routes[(u + k * 7) % routes.len()].clone())
                .collect()
        };
        {
            let net = Network::connect(&url).unwrap();
            add_user(&net, "boss", "network_admin", Scope::default());
            for u in 0..USERS {
                let who = format!("u{u}");
                if some_see_all && u % 2 == 1 {
                    add_user(&net, &who, "viewer", Scope::line("CH"));
                    continue;
                }
                let mine = of(u);
                add_user(&net, &who, "designer", route_scope(&mine[0]));
                for r in &mine[1..] {
                    give(&url, &who, "designer", route_scope(r));
                }
            }
        }
        cluster.wait_for_locks_gone("net");
        let mut o = local("abcd2345");
        o.max_per_address = 1000;
        let server = Server::start_network(o, net_options(&url)).unwrap();
        let stats = || -> serde_json::Value {
            serde_json::from_str(&server.probe(crate::network::Probe::Stats).unwrap()).unwrap()
        };
        let mut all: Vec<Joined> = (0..USERS)
            .map(|u| {
                let who = format!("u{u}");
                let how = NetJoin {
                    working_set: Some(WorkingSetSpec {
                        name: String::new(),
                        model: "CH".into(),
                        picks: (of(u).into_iter())
                            .map(|route| Pick::Route { route })
                            .collect(),
                    }),
                    file: Some(dir.join(format!("{who}.ohl"))),
                    ..NetJoin::default()
                };
                join_network(&server.invitation_for(&who), &who, &how, &mut |_| {}).unwrap()
            })
            .collect();
        let boss = join_network(
            &server.invitation_for("boss"),
            "boss",
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap();
        // The other screen: its replica takes what comes.
        let other = all.pop().unwrap();
        let (tx, came) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let screen = std::thread::spawn({
            let (stop, file) = (stop.clone(), dir.join(format!("u{}.ohl", USERS - 1)));
            move || {
                let mut replica = Session::open(&file).unwrap();
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    let got = other
                        .link
                        .recv_timeout(std::time::Duration::from_millis(20));
                    if let Some(crate::client::Incoming::Msg(ServerMsg::Rows(r))) = got {
                        let here = Instant::now();
                        take_rows(&mut replica, "other", &r).unwrap();
                        tx.send((here, Instant::now())).unwrap();
                    }
                }
            }
        });
        let line = {
            let net = Network::connect(&url).unwrap();
            let s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
            s.line().clone()
        };
        let section = (line.sections.iter())
            .find(|x| x.points.iter().any(|q| q.structure == own))
            .unwrap()
            .clone();
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            if v.is_empty() {
                "–".to_owned()
            } else {
                format!("{:.1} / {:.1}", v[v.len() / 2], v[v.len() - 1])
            }
        };
        println!(
            "{each} route(s) a set, {}, ms (median / largest):",
            if some_see_all {
                "half of the members see the whole line"
            } else {
                "each member sees their own"
            }
        );
        let mut n = 0;
        let mut far = 0.0;
        for what in [
            "a structure moved 10 mm",
            "a structure moved 5 m",
            "a shared tower moved 10 mm",
            "a wind factor",
            "a structure added",
            "a section over two routes added",
            "undone",
            "a library file",
            "a branch with one move merged",
        ] {
            while came.try_recv().is_ok() {}
            let before = stats();
            let (mut asked, mut there, mut taken) = (vec![], vec![], vec![]);
            for k in 0..TIMES {
                let put = |kind: Kind, id: &str, value: serde_json::Value| Op::Do {
                    command: Command::Put {
                        kind,
                        id: id.into(),
                        value,
                        ord: None,
                    },
                };
                far += 0.01;
                let op = match what {
                    "a structure moved 10 mm" => {
                        moved(&own, [at_own[0] + far, at_own[1], at_own[2]])
                    }
                    "a structure moved 5 m" => {
                        let by = if k % 2 == 0 { 5.0 } else { 0.0 };
                        moved(&own, [at_own[0] + by + far, at_own[1], at_own[2]])
                    }
                    "a shared tower moved 10 mm" => moved(&shared, [at[0] + far, at[1], at[2]]),
                    "a wind factor" => Op::Do {
                        command: Command::SetWindFactor {
                            section: section.id.clone(),
                            spans: [0, 0],
                            factor: 1.0 + far,
                        },
                    },
                    "a structure added" => {
                        let mut x = line.structure(&own).unwrap().clone();
                        x.id = format!("NEW{k}");
                        x.position[0] += 40.0 + k as f64;
                        x.routes = vec![on[0].clone()];
                        put(Kind::Structure, &x.id, serde_json::to_value(&x).unwrap())
                    }
                    "a section over two routes added" => {
                        let mut x = section.clone();
                        x.id = format!("NEWS{k}");
                        x.span_points.clear();
                        x.points.truncate(2);
                        x.points[0].structure.clone_from(&own);
                        x.points[1].structure.clone_from(&shared);
                        put(Kind::Section, &x.id, serde_json::to_value(&x).unwrap())
                    }
                    "undone" => Op::Undo,
                    "a library file" => Op::PutLibrary {
                        kind: "weather".into(),
                        name: "extra.ohlwc".into(),
                        text: format!("# {k}\n"),
                    },
                    _ => {
                        let name = format!("b{k}");
                        if k == 0 {
                            let first = Op::Commit {
                                message: "first".into(),
                            };
                            ask(&boss, &mut n, "main", first).ok();
                        }
                        let made = Op::CreateLine {
                            name: name.clone(),
                            from: "main".into(),
                        };
                        let commit = Op::Commit {
                            message: "moved".into(),
                        };
                        ask(&boss, &mut n, "main", made).unwrap();
                        let p = [at_own[0] + far, at_own[1] + 0.5, at_own[2]];
                        ask(&boss, &mut n, &name, moved(&own, p)).unwrap();
                        ask(&boss, &mut n, &name, commit).unwrap();
                        Op::Merge {
                            other: name,
                            message: None,
                            choices: Default::default(),
                        }
                    }
                };
                let t = Instant::now();
                if let Err(e) = ask(&boss, &mut n, "main", op) {
                    println!("  {what}: {e}");
                    continue;
                }
                asked.push(t.elapsed().as_secs_f64() * 1e3);
                if let Ok((here, held)) = came.recv_timeout(std::time::Duration::from_secs(20)) {
                    there.push((here - t).as_secs_f64() * 1e3);
                    taken.push((held - t).as_secs_f64() * 1e3);
                }
            }
            let after = stats();
            let new = |k: &str| -> Vec<f64> {
                let (Some(a), Some(b)) = (after[k].as_array(), before[k].as_array()) else {
                    return Vec::new();
                };
                a[b.len().min(a.len())..]
                    .iter()
                    .filter_map(serde_json::Value::as_f64)
                    .collect()
            };
            println!(
                "  {what}: the whole edit {}, of it the rows {}; sets touched {}, worked out \
                 whole {}, routes worked out {}; answered {}; come to the other user {}, in their replica {}",
                median(&mut new("applied_ms")),
                median(&mut new("rows_ms")),
                median(&mut new("rows_sets")),
                median(&mut new("rows_whole")),
                median(&mut new("rows_routes")),
                median(&mut asked),
                median(&mut there),
                median(&mut taken),
            );
        }
        println!("  worked out whole: {}", stats()["rows_why"]);
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        screen.join().unwrap();
        drop((all, boss));
        server.stop();
    }
}
