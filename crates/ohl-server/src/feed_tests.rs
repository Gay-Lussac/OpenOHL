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
//! hold after every change what the server's model does of its set, as far
//! as its user may see it then: what joining anew gives, which twins of
//! the members (the same rights) do. Without PostgreSQL's binaries the
//! tests say so and pass.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ohl_session::rights::{HIDDEN_REFUSAL, Scope, UserRights};
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::rights::{DbResolve, RightsCommand as R};

use crate::client::{Joined, NetJoin, join_network, take_rows};
use crate::network_rights::{Places, visible};
use crate::network_tests::{add_user, local, moved, net_options};
use crate::rights_tests::pump;
use crate::routes_tests::{admin, give, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn below(&mut self, n: usize) -> usize {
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
    /// The perimeter of its set: none once its user may not see all that
    /// lies in it.
    perimeter: f64,
    /// The objects taken from it so far because they were hidden, and
    /// those it was given again.
    taken: usize,
    given: usize,
    /// The notices it was sent.
    told: usize,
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
        perimeter: ohl_session::working_set::PERIMETER_M,
        taken: 0,
        given: 0,
        told: 0,
    })
}

/// `op` by the admin; its answer. An answer that the server failed inside
/// is a difference its own comparison found (said in its log).
pub(crate) fn ask(j: &Joined, n: &mut u64, line: &str, op: Op) -> Result<String, String> {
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

type Objects = BTreeSet<(Kind, String)>;

/// The set of `picks` that `rights` may see of `s` within `perimeter` (the
/// objects of its extent and of its own), and whether something of it, or
/// of its perimeter alone, is hidden.
fn seen_set(
    s: &mut Session,
    places: &Places,
    rights: &UserRights,
    picks: &[Pick],
    perimeter: f64,
) -> (Objects, Objects, bool, bool) {
    let e = s.extent_within(picks, perimeter);
    let mut sees = |k: &(Kind, String)| visible(rights, "CH", s, places, k.0, &k.1);
    let keep: BTreeSet<(Kind, String)> = e.keep.iter().filter(|k| sees(k)).cloned().collect();
    let wanted = e.wanted.intersection(&keep).cloned().collect();
    let hidden = |near: bool| (e.keep.difference(&keep)).any(|k| e.near.contains(k) == near);
    let (own, near) = (hidden(false), hidden(true));
    (keep, wanted, own, near)
}

/// Everything sent up to the network's position now taken by each member:
/// no row of an object its user may not see, and its replica what the
/// server's model holds of its set as far as they see it. With `anew`, each
/// member's twin joins now: refused where the set reaches what is hidden,
/// else given the same.
fn settle(url: &str, server: &Server, dir: &Path, members: &mut [Member], at: &str, anew: bool) {
    let net = Network::connect(url).unwrap();
    let (seq, step) = net.position().unwrap();
    let now = crate::Position {
        seq,
        step: step as u32,
    };
    let mut s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
    let places = Places::of_session(&mut s);
    let all = s.held();
    for m in members {
        let got = pump(
            &m.j,
            &mut Vec::new(),
            |x| matches!(x, ServerMsg::Heartbeat { at: h, .. } if *h >= now),
        );
        let rights = net.rights().unwrap().compile(m.who, &DbResolve(&net));
        let mut taken = 0;
        for r in got.iter() {
            let r = match r {
                ServerMsg::Rows(r) => r,
                ServerMsg::Notice { text } => {
                    assert!(text.contains("NOT ON THE SAFE SIDE"), "{at}: {text}");
                    m.told += 1;
                    continue;
                }
                _ => continue,
            };
            for p in &r.rows.puts {
                assert!(
                    visible(&rights, "CH", &mut s, &places, p.kind, &p.id),
                    "{at}: {} is sent {:?} {}, hidden from them",
                    m.who,
                    p.kind,
                    p.id
                );
                m.given += usize::from(!m.replica.has_object(p.kind, &p.id));
            }
            taken += (r.rows.deletes.iter())
                .filter(|(k, id)| s.has_object(*k, id))
                .count();
            take_rows(&mut m.replica, m.who, r).unwrap();
        }
        m.taken += taken;
        let mut set = seen_set(&mut s, &places, &rights, &m.picks, m.perimeter);
        if m.perimeter > 0.0 && set.3 {
            m.perimeter = 0.0;
            set = seen_set(&mut s, &places, &rights, &m.picks, 0.0);
        }
        let (keep, wanted, hidden, _) = set;
        let held = m.replica.held();
        let said: Vec<String> = (keep.iter().chain(held.keys()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|k| all.get(k).filter(|_| keep.contains(k)) != held.get(k))
            .map(|k| {
                let what = match (keep.contains(k), held.contains_key(k)) {
                    (true, true) => "is old",
                    (true, false) => "is missing",
                    _ => "should not be there",
                };
                let on = s.object_routes(std::slice::from_ref(k)).remove(0);
                format!("{:?} {} {what} (on {on:?})", k.0, k.1)
            })
            .collect();
        assert!(said.is_empty(), "{at}: {}'s replica: {said:?}", m.who);
        assert_eq!(
            m.replica.part(),
            Some(&wanted),
            "{at}: {}'s working set",
            m.who
        );
        // Nothing it holds refers to a line object it does not.
        for (k, id) in held.keys() {
            for (of, other, _) in m.replica.object_refs(*k, id) {
                assert!(
                    m.replica.has_object(of, &other),
                    "{at}: {}'s replica holds {k:?} {id}, not {of:?} {other} it refers to",
                    m.who
                );
            }
        }
        if !anew {
            continue;
        }
        let twin = twin(m.who);
        match try_join(server, twin, m.picks.clone(), dir) {
            Err(e) => assert!(hidden, "{at}: {twin} joining anew: {e}"),
            Ok(mut t) => {
                assert!(!hidden, "{at}: {twin} joined a set reaching what is hidden");
                // (A perimeter once left out stays so until one joins anew.)
                let full = ohl_session::working_set::PERIMETER_M;
                let near = seen_set(&mut s, &places, &rights, &m.picks, full).3;
                if near || m.perimeter > 0.0 {
                    assert!(
                        t.replica.held() == held,
                        "{at}: {} holds not what {twin} is given",
                        m.who
                    );
                    assert_eq!(t.replica.part(), m.replica.part(), "{at}: {twin}");
                    assert_eq!(
                        t.replica.part_users(),
                        m.replica.part_users(),
                        "{at}: {twin}"
                    );
                }
                t.told = 0;
                drop(t);
                let started = std::time::Instant::now();
                while server.peers().iter().any(|p| p.user == twin) {
                    assert!(started.elapsed() < crate::tests::WAIT);
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
    }
}

/// The members' twins: users of the same rights.
fn twin(who: &str) -> &'static str {
    match who {
        "vera" => "vera2",
        "rosa" => "rosa2",
        "tina" => "tina2",
        "paul" => "paul2",
        "rita" => "rita2",
        "pia" => "pia2",
        "tom" => "tom2",
        _ => "dan2",
    }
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
        // (Each with a twin of the same rights, to join anew.)
        let g = 3000.0;
        let region = vec![
            [b[0] - g, b[1] - g],
            [b[2] + g, b[1] - g],
            [b[2] + g, b[3] + g],
            [b[0] - g, b[3] + g],
        ];
        for n in ["", "2"] {
            let named = |who: &str| format!("{who}{n}");
            add_user(&net, &named("vera"), "viewer", Scope::line("CH"));
            add_user(&net, &named("rosa"), "designer", route_scope(&two[0]));
            add_user(&net, &named("tina"), "designer", route_scope(&two[0]));
            give(&url, &named("tina"), "designer", route_scope(&two[1]));
            add_user(
                &net,
                &named("paul"),
                "designer",
                Scope {
                    route: Some(two[0].clone()),
                    from_structure: Some(from.clone()),
                    to_structure: Some(to.clone()),
                    ..Scope::default()
                },
            );
            // tom designs the second route: of the first, his set holds the
            // tower they share.
            add_user(&net, &named("tom"), "designer", route_scope(&two[1]));
            // (paul sees the whole route, and designs its part.)
            give(&url, &named("paul"), "viewer", route_scope(&two[0]));
            add_user(
                &net,
                &named("rita"),
                "viewer",
                Scope {
                    region: Some(region.clone()),
                    ..Scope::default()
                },
            );
            // pia sees the line but a part of the first route, away from
            // the tower it shares with the second, hers.
            add_user(&net, &named("pia"), "viewer", Scope::line("CH"));
            let i = ids.iter().position(|x| *x == shared).unwrap();
            let (a, b) = if i > ids.len() / 2 {
                (0, 3)
            } else {
                (ids.len() - 4, ids.len() - 1)
            };
            admin(
                &url,
                "admin",
                R::Assign {
                    subject: ohl_session::rights::Subject::User(named("pia")),
                    role: None,
                    deny: true,
                    scope: Scope {
                        route: Some(two[0].clone()),
                        from_structure: Some(ids[a].clone()),
                        to_structure: Some(ids[b].clone()),
                        ..Scope::default()
                    },
                    note: String::new(),
                },
            )
            .unwrap();
            add_user(&net, &named("dan"), "viewer", Scope::line("CH"));
            admin(
                &url,
                "admin",
                R::Assign {
                    subject: ohl_session::rights::Subject::User(named("dan")),
                    role: None,
                    deny: true,
                    scope: Scope {
                        object: Some(far.clone()),
                        ..Scope::default()
                    },
                    note: String::new(),
                },
            )
            .unwrap();
        }
    }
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
        join(&server, "pia", vec![route(&two[1])], &dir),
        join(&server, "tom", vec![route(&two[1])], &dir),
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
    settle(&url, &server, &dir, &mut members, "joined", true);
    for step in 0..63usize {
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
        let (what, op) = match step % 21 {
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
                x.routes = match r.below(3) {
                    2 => two.clone(),
                    k => vec![two[k].clone()],
                };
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
            // An alignment bent away from what stands beside it, a tower
            // moved out of the region: each back, and again.
            14 | 18 => {
                let own: Vec<_> = (line.alignments.iter())
                    .filter(|a| a.route == two[0] && a.points.len() > 2)
                    .collect();
                let a = own[r.below(own.len())];
                let index = 1 + r.below(a.points.len() - 2);
                let at = (line.alignment_points.iter())
                    .find(|x| x.id == a.points[index])
                    .unwrap()
                    .position;
                (
                    "an alignment bent",
                    Op::Do {
                        command: Command::MoveAlignmentPoint {
                            route: a.id.clone(),
                            index,
                            position: [at[0] + 700.0, at[1] + 500.0, at[2]],
                        },
                    },
                )
            }
            16 => ("moved far", moved(&any.id, [p[0] + 9000.0, p[1], p[2]])),
            15 | 17 | 19 => ("undone", Op::Undo),
            _ => ("moved", moved(&any.id, [p[0] + by, p[1] - by, p[2]])),
        };
        if ask(&boss, &mut n, "main", op).is_ok() {
            *done.entry(what).or_default() += 1;
        }
        let at = format!("step {step}, {what}");
        settle(&url, &server, &dir, &mut members, &at, step % 3 == 1);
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
    println!("{done:?}");
    for m in &members {
        println!(
            "{}: {} objects taken, {} came, {} notices",
            m.who, m.taken, m.given, m.told
        );
    }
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
        "an alignment bent",
        "moved far",
    ] {
        assert!(done.contains_key(what), "none applied: {what} ({done:?})");
    }
    // The rights by route, by a part and by region: each lost something to
    // a change, was told so, and was given something.
    for who in ["rosa", "rita", "pia"] {
        let m = members.iter().find(|m| m.who == who).unwrap();
        assert!(m.taken > 0 && m.given > 0 && m.told > 0, "{who}");
    }
    let vera = members.iter().find(|m| m.who == "vera").unwrap();
    assert_eq!(vera.told, 0);
    drop(members);
    drop(boss);
    server.stop();
}

/// A tower of a designer's set put on a route they may not see, while
/// edits of theirs are on the way: the tower and what hangs on it are taken
/// from the replica, the edit of it is refused and changes nothing, the
/// edit of another tower stands; put back on its route, all of it comes
/// again, whole.
#[test]
fn an_edit_of_an_object_taken_away_is_refused_the_others_stand() {
    let Some((cluster, url)) = one_model("taken", 240) else {
        return;
    };
    let dir = cluster.scratch().join("taken");
    std::fs::create_dir_all(&dir).unwrap();
    let net = Network::connect(&url).unwrap();
    let mut s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
    let line = s.line().clone();
    let keys: Vec<(Kind, String)> = (line.structures.iter())
        .map(|x| (Kind::Structure, x.id.clone()))
        .collect();
    let on = s.object_routes(&keys);
    let alone: BTreeMap<&str, &str> = (keys.iter().zip(&on))
        .filter(|(_, r)| r.len() == 1)
        .map(|((_, id), r)| (id.as_str(), r.first().unwrap().as_str()))
        .collect();
    // A route with three towers of its own, and another route.
    let route = (line.routes.iter())
        .map(|r| r.id.as_str())
        .find(|r| {
            alone.values().filter(|x| *x == r).count() > 3
                && !s.route_detail(r).unwrap().structures.is_empty()
        })
        .expect("a route of its own towers")
        .to_owned();
    let other = (line.routes.iter())
        .find(|r| r.id != route)
        .unwrap()
        .id
        .clone();
    let own: Vec<&ohl_line::Structure> = (line.structures.iter())
        .filter(|x| alone.get(x.id.as_str()) == Some(&route.as_str()))
        .collect();
    add_user(&net, "rosa", "designer", route_scope(&route));
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let boss = join_network(
        &server.invitation_for("admin"),
        "admin",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let mut rosa = join(
        &server,
        "rosa",
        vec![Pick::Route {
            route: route.clone(),
        }],
        &dir,
    );
    let mut n = 0;
    let gone = own[0].clone();
    let kept = own[own.len() - 1].clone();
    let before = rosa.replica.held();
    // (Their view is where the tower stands.)
    let look_there = |j: &Joined| {
        let around = crate::network_tests::tiles_around(gone.position, 1);
        let tiles = (around.iter())
            .map(|k| crate::HeldTile {
                tile: *k,
                rev: None,
            })
            .collect();
        let routes = Vec::new();
        j.link.send(ClientMsg::Interest { routes, tiles }).unwrap();
        let mut came = 0;
        pump(j, &mut Vec::new(), |m| {
            came += usize::from(matches!(m, ServerMsg::Tile(_)));
            came == around.len()
        });
    };
    look_there(&rosa.j);
    let mut away = gone.clone();
    away.routes = vec![other];
    ask(
        &boss,
        &mut n,
        "main",
        Op::Do {
            command: Command::Put {
                kind: Kind::Structure,
                id: gone.id.clone(),
                value: serde_json::to_value(&away).unwrap(),
                ord: None,
            },
        },
    )
    .unwrap();
    // Theirs, sent before they read of it.
    let edits = [
        moved(&gone.id, [gone.position[0] + 1.0, gone.position[1], 0.0]),
        moved(
            &kept.id,
            [kept.position[0] + 1.0, kept.position[1], kept.position[2]],
        ),
    ];
    for (i, op) in edits.into_iter().enumerate() {
        rosa.j
            .link
            .send(ClientMsg::RequestOn {
                id: 100 + i as u64,
                model: "CH".into(),
                op,
                line: "main".into(),
            })
            .unwrap();
    }
    let got = pump(&rosa.j, &mut Vec::new(), |m| {
        matches!(m, ServerMsg::Response { id: 101, .. })
    });
    let answer = |id: u64| {
        (got.iter())
            .find_map(|m| match m {
                ServerMsg::Response { id: i, result } if *i == id => Some(result.clone()),
                _ => None,
            })
            .unwrap()
    };
    // The tower's new place and route: told to nobody who sees it no more.
    assert!((got.iter()).any(|m| matches!(m, ServerMsg::TilesChanged { .. })));
    for m in &got {
        if let ServerMsg::Change(c) = m {
            assert!(!format!("{:?}", c.op).contains(&gone.id), "{c:?}");
        }
    }
    let why = answer(100).unwrap_err();
    assert!(
        why.contains(HIDDEN_REFUSAL) && !why.contains(&gone.id),
        "{why}"
    );
    answer(101).unwrap();
    // The rows came first, then what is said of them, then the answers.
    let place = |f: &dyn Fn(&ServerMsg) -> bool| got.iter().position(f).unwrap();
    let rows = place(&|m| matches!(m, ServerMsg::Rows(_)));
    let said = place(&|m| matches!(m, ServerMsg::Notice { .. }));
    let refused = place(&|m| matches!(m, ServerMsg::Response { id: 100, .. }));
    assert!(rows < said && said < refused, "{rows} {said} {refused}");
    for m in &got {
        if let ServerMsg::Rows(r) = m {
            take_rows(&mut rosa.replica, "rosa", r).unwrap();
        }
    }
    assert!(!rosa.replica.has_object(Kind::Structure, &gone.id));
    let at = |s: &Session, id: &str| s.line().structure(id).map(|x| x.position);
    assert_eq!(
        at(&rosa.replica, &kept.id),
        Some([kept.position[0] + 1.0, kept.position[1], kept.position[2]])
    );
    settle(
        &url,
        &server,
        &dir,
        std::slice::from_mut(&mut rosa),
        "taken",
        false,
    );
    // Back on its route: whole again.
    ask(
        &boss,
        &mut n,
        "main",
        Op::Do {
            command: Command::Put {
                kind: Kind::Structure,
                id: gone.id.clone(),
                value: serde_json::to_value(&gone).unwrap(),
                ord: None,
            },
        },
    )
    .unwrap();
    settle(
        &url,
        &server,
        &dir,
        std::slice::from_mut(&mut rosa),
        "back",
        false,
    );
    assert!(before.keys().eq(rosa.replica.held().keys()));
    assert_eq!(at(&rosa.replica, &gone.id), Some(gone.position));
    // Moved out of the region somebody sees: neither its new place nor the
    // move is told to them.
    let b = (line.structures.iter()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, x| {
        let [e, n, _] = x.position;
        [b[0].min(e), b[1].min(n), b[2].max(e), b[3].max(n)]
    });
    let (w, s, e, n_) = (b[0] - 3e3, b[1] - 3e3, b[2] + 3e3, b[3] + 3e3);
    add_user(
        &net,
        "rita",
        "viewer",
        Scope {
            region: Some(vec![[w, s], [e, s], [e, n_], [w, n_]]),
            ..Scope::default()
        },
    );
    let rita = join(&server, "rita", vec![Pick::Route { route }], &dir);
    assert!(rita.replica.has_object(Kind::Structure, &gone.id));
    look_there(&rita.j);
    let far = [e + 20e3, gone.position[1], gone.position[2]];
    ask(&boss, &mut n, "main", moved(&gone.id, far)).unwrap();
    // (Refused, a viewer's; what was sent before it has come with it.)
    rita.j
        .link
        .send(ClientMsg::RequestOn {
            id: 200,
            model: "CH".into(),
            op: moved(&kept.id, kept.position),
            line: "main".into(),
        })
        .unwrap();
    let got = pump(&rita.j, &mut Vec::new(), |m| {
        matches!(m, ServerMsg::Response { id: 200, .. })
    });
    let taken = (got.iter()).any(|m| match m {
        ServerMsg::Rows(r) => (r.rows.deletes).contains(&(Kind::Structure, gone.id.clone())),
        _ => false,
    });
    assert!(taken, "still in their set");
    assert!((got.iter()).any(|m| matches!(m, ServerMsg::TilesChanged { .. })));
    for m in &got {
        if let ServerMsg::Change(c) = m {
            assert!(!format!("{:?}", c.op).contains(&gone.id), "{c:?}");
        }
    }
    drop(rita);
    drop(rosa);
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
