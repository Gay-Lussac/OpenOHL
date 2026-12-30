// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A merge into the main branch followed by the objects it changed, as an
//! edit is (2026-12-29), on a throwaway PostgreSQL cluster holding a small
//! synthetic country as one model: after each merge, approved review and
//! revert, and after each undone and done again, all the server keeps of the
//! model is what made again from the database would be; a map tile not told
//! as changed is the one it was; no result stays up to date whose inputs a
//! merge changed; one made to fail or to crash between its parts leaves the
//! database as it was.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use ohl_session::rights::Scope;
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;

use crate::client::{Joined, NetJoin, join_network};
use crate::feed_tests::{Rng, ask};
use crate::network::{Probe, Step};
use crate::network_tests::{add_user, local, moved, net_options, tiles_around};
use crate::rights_tests::{pump, pump_for};
use crate::routes_tests::{one_model, route_scope};
use crate::scoped_tests::{RULES, area};
use crate::server::Server;
use crate::{ClientMsg, HeldTile, Op, ScopedCheck, ServerMsg, TileKey, TilePackage};

const MAIN: &str = "main";

fn put(kind: Kind, id: &str, value: serde_json::Value) -> Op {
    Op::Do {
        command: Command::Put {
            kind,
            id: id.into(),
            value,
            ord: None,
        },
    }
}

fn library(kind: &str, name: &str, text: String) -> Op {
    Op::PutLibrary {
        kind: kind.into(),
        name: name.into(),
        text,
    }
}

fn delete(kind: Kind, id: &str) -> Op {
    Op::Do {
        command: Command::Delete {
            kind,
            id: id.into(),
            confirm: true,
        },
    }
}

fn commit(message: &str) -> Op {
    Op::Commit {
        message: message.into(),
    }
}

/// The weather cases with "10 °C" at `t` °C.
fn weather(t: f64) -> Op {
    let text = format!(
        "format = \"ohl-weather-cases\"\nversion = 1\nname = \"test\"\n\n[[case]]\n\
         name = \"10 °C\"\ntags = [\"loads\"]\ntemperature = \"{t} °C\"\n"
    );
    library("weather", "test.ohlwc", text)
}

/// The shipped wires, the synthetic country's `times` as heavy.
fn wires(times: f64) -> Op {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../libraries/cables/acsr-examples.ohlw");
    let text = std::fs::read_to_string(file).unwrap();
    let heavy = text.replace("1.094 lbm/ft", &format!("{} lbm/ft", 1.094 * times));
    library("cables", "acsr-examples.ohlw", heavy)
}

/// How a branch comes into the main one.
#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    Merge,
    /// As a review's, asked from the branch itself.
    Review,
}

/// The network, its admin and the main branch's line as the database has it.
struct Net {
    url: String,
    server: Server,
    boss: Joined,
    n: u64,
}

impl Net {
    fn start(url: &str) -> Self {
        let server = Server::start_network(local("abcd2345"), net_options(url)).unwrap();
        let mut n = Self {
            url: url.into(),
            boss: join(&server, "admin"),
            server,
            n: 0,
        };
        n.ask(MAIN, commit("first")).ok();
        n
    }

    fn open(&self) -> Session {
        let net = Network::connect(&self.url).unwrap();
        Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap()
    }

    fn ask(&mut self, line: &str, op: Op) -> Result<String, String> {
        ask(&self.boss, &mut self.n, line, op)
    }

    /// A branch `name` with `edits`, committed.
    fn branch(&mut self, name: &str, edits: &[Op]) {
        let made = Op::CreateLine {
            name: name.into(),
            from: MAIN.into(),
        };
        self.ask(MAIN, made).unwrap();
        for op in edits {
            let r = self.ask(name, op.clone());
            r.unwrap_or_else(|e| panic!("{name}: {op:?}: {e}"));
        }
        self.ask(name, commit("on it")).unwrap();
    }

    fn merge(&mut self, name: &str, how: How) -> Result<String, String> {
        match how {
            How::Merge => {
                let op = Op::Merge {
                    other: name.into(),
                    message: None,
                    choices: Default::default(),
                };
                self.ask(MAIN, op)
            }
            How::Review => {
                let submit = Op::SubmitReview {
                    branch: name.into(),
                    target: MAIN.into(),
                    reviewers: Vec::new(),
                    note: String::new(),
                };
                self.ask(name, submit).unwrap();
                let id = self.open().reviews().unwrap().iter().map(|r| r.id).max();
                let op = Op::MergeReview {
                    id: id.unwrap(),
                    message: None,
                    choices: Default::default(),
                };
                self.ask(name, op)
            }
        }
    }

    /// All the server keeps of the model is what made again would be.
    fn compare(&self, at: &str) {
        let same = self.server.probe(Probe::Compare("CH".into()));
        same.unwrap_or_else(|e| panic!("{at}: {e}"));
    }

    fn stats(&self) -> serde_json::Value {
        serde_json::from_str(&self.server.probe(Probe::Stats).unwrap()).unwrap()
    }

    /// How many changes of the versions were followed at large.
    fn at_large(&self) -> u64 {
        let s = self.stats();
        let by = s["at_large"].as_object().unwrap();
        by.values().filter_map(serde_json::Value::as_u64).sum()
    }
}

fn join(server: &Server, who: &str) -> Joined {
    join_network(
        &server.invitation_for(who),
        who,
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap()
}

/// `tiles` as the server gives them now, each made anew.
fn packages(j: &Joined, server: &Server, tiles: &[TileKey]) -> BTreeMap<TileKey, TilePackage> {
    server.probe(Probe::ClearCaches).unwrap();
    let held = |t: &TileKey| HeldTile {
        tile: *t,
        rev: None,
    };
    let ask = |tiles: Vec<HeldTile>| {
        let routes = Vec::new();
        j.link.send(ClientMsg::Interest { routes, tiles }).unwrap();
    };
    // (None looked at, then all: each is given again.)
    ask(Vec::new());
    ask(tiles.iter().map(held).collect());
    let mut out: BTreeMap<TileKey, TilePackage> = BTreeMap::new();
    let got = pump(j, &mut Vec::new(), |m| {
        if let ServerMsg::Tile(p) = m {
            out.insert(p.tile, (**p).clone());
        }
        out.len() == tiles.len()
    });
    drop(got);
    out
}

/// What the tests change: a structure of the first route alone, the tower
/// it shares with the second, a neighbour of that on the second.
struct Where {
    routes: [String; 2],
    own: String,
    shared: String,
    beyond: String,
}

fn places(s: &mut Session) -> Where {
    let line = s.line().clone();
    let keys: Vec<(Kind, String)> = (line.structures.iter())
        .map(|x| (Kind::Structure, x.id.clone()))
        .collect();
    let on: BTreeMap<String, BTreeSet<String>> = (keys.iter().map(|k| k.1.clone()))
        .zip(s.object_routes(&keys))
        .collect();
    // A tower two routes share, a section of the one and of the other on
    // it, the next tower of the second alone.
    for x in line.structures.iter().filter(|x| on[&x.id].len() == 2) {
        let two: Vec<String> = on[&x.id].iter().cloned().collect();
        let next = |r: &String| {
            line.sections.iter().find_map(|c| {
                let k = c.points.iter().position(|p| p.structure == x.id)?;
                let near = [k.checked_sub(1), Some(k + 1)];
                (near.into_iter().flatten())
                    .filter_map(|k| c.points.get(k))
                    .map(|p| p.structure.clone())
                    .find(|t| on[t].len() == 1 && on[t].contains(r))
            })
        };
        if let (Some(own), Some(beyond)) = (next(&two[0]), next(&two[1])) {
            return Where {
                routes: [two[0].clone(), two[1].clone()],
                own,
                shared: x.id.clone(),
                beyond,
            };
        }
    }
    panic!("no tower shared by two routes")
}

/// The edits a branch makes, by what they are; `k` makes them others each
/// time.
fn edits(s: &Session, w: &Where, k: usize) -> Vec<(&'static str, Vec<Op>)> {
    let line = s.line();
    let at = |id: &str| line.structure(id).unwrap().position;
    let by = 0.3 + 0.1 * k as f64;
    let shift = |id: &str| moved(id, [at(id)[0] + by, at(id)[1], at(id)[2] + by]);
    let structure = |id: &str| line.structure(id).unwrap().clone();
    let json = |x: &ohl_line::Structure| serde_json::to_value(x).unwrap();
    let mut on_other = structure(&w.own);
    on_other.routes = vec![w.routes[1].clone()];
    let mut more = structure(&w.own);
    more.id = format!("NEW{k}");
    more.position[0] += 60.0;
    let through = (line.sections.iter())
        .find(|c| c.points.iter().any(|p| p.structure == w.shared))
        .unwrap();
    let mut wire = through.clone();
    wire.id = format!("NEWS{k}");
    wire.span_points.clear();
    let mut route = (line.routes.iter())
        .find(|r| r.id == w.routes[1])
        .unwrap()
        .clone();
    route.name = format!("renamed {k}");
    let mut parameters = ohl_line::parameters::Parameters::default();
    parameters.defaults.air_density_factor = 0.7 + by / 10.0;
    route.parameters = Some(parameters);
    let bent = (line.alignments.iter())
        .find(|a| a.route == w.routes[0] && a.points.len() > 2)
        .unwrap();
    let p = (line.alignment_points.iter())
        .find(|p| p.id == bent.points[1])
        .unwrap()
        .position;
    let mut path = bent.clone();
    path.id = format!("NEWA{k}");
    vec![
        ("a structure moved", vec![shift(&w.own)]),
        (
            "a shared tower moved, a section through it added",
            vec![
                shift(&w.shared),
                put(
                    Kind::Section,
                    &wire.id,
                    serde_json::to_value(&wire).unwrap(),
                ),
            ],
        ),
        (
            "a structure on another route, one added",
            vec![
                put(Kind::Structure, &w.own, json(&on_other)),
                put(Kind::Structure, &more.id, json(&more)),
            ],
        ),
        (
            "a structure deleted with its sections",
            vec![delete(Kind::Structure, &w.beyond)],
        ),
        (
            "a route's parameters",
            vec![put(
                Kind::Route,
                &route.id,
                serde_json::to_value(&route).unwrap(),
            )],
        ),
        (
            "an alignment bent",
            vec![Op::Do {
                command: Command::MoveAlignmentPoint {
                    route: bent.id.clone(),
                    index: 1,
                    position: [p[0] + 700.0, p[1] + 500.0, p[2]],
                },
            }],
        ),
        ("a library of wires", vec![wires(1.1 + by)]),
        ("weather cases", vec![weather(20.0 + by)]),
        (
            "an alignment added",
            vec![put(
                Kind::Alignment,
                &path.id,
                serde_json::to_value(&path).unwrap(),
            )],
        ),
    ]
}

/// After every merge, review and revert, and after each of them undone and
/// done again: the server keeps what reading the model again would give
/// (its indexes in the database, its tiles, places and uses, the routes out
/// of date), the members' sets are fed as worked out whole (the debug
/// comparison), and a tile not told as changed is as it was.
#[test]
fn a_merge_is_followed_as_the_model_made_again() {
    let Some((cluster, url)) = one_model("merges", 240) else {
        return;
    };
    let db = Network::connect(&url).unwrap();
    add_user(&db, "vera", "viewer", Scope::line("CH"));
    let mut net = Net::start(&url);
    let w = places(&mut net.open());
    add_user(&db, "rosa", "designer", route_scope(&w.routes[0]));
    let sets: Vec<Joined> = (["vera", "rosa"].iter().enumerate())
        .map(|(k, who)| {
            let route = w.routes[0].clone();
            let how = NetJoin {
                working_set: Some(WorkingSetSpec {
                    name: String::new(),
                    model: "CH".into(),
                    picks: vec![Pick::Route { route }],
                }),
                file: Some(cluster.scratch().join(format!("set{k}.ohl"))),
                ..NetJoin::default()
            };
            join_network(&net.server.invitation_for(who), who, &how, &mut |_| {}).unwrap()
        })
        .collect();
    let shared = net.open().line().structure(&w.shared).unwrap().position;
    let tiles = tiles_around(shared, 2);
    let mut seen = packages(&net.boss, &net.server, &tiles);
    let mut kept = 0;
    let (mut as_edits, mut large) = (Vec::new(), Vec::new());
    let count = edits(&net.open(), &w, 0).len();
    for k in 0..2 * count {
        let s = net.open();
        let (what, ops) = edits(&s, &w, k).swap_remove(k % count);
        let how = [How::Merge, How::Review][k / count];
        let at = format!("{what} ({how:?})");
        let name = format!("b{k}");
        net.branch(&name, &ops);
        // Every other one three ways: the main branch moved on meanwhile.
        if k % 2 == 1 {
            let far = (s.line().structures.iter())
                .rfind(|x| ![&w.own, &w.shared, &w.beyond].contains(&&x.id))
                .unwrap();
            let p = far.position;
            net.ask(MAIN, moved(&far.id, [p[0] + 0.5, p[1], p[2]]))
                .unwrap();
            net.ask(MAIN, commit("meanwhile")).unwrap();
        }
        let before = net.at_large();
        let revert = Op::Revert {
            revision: MAIN.into(),
            message: None,
            choices: Default::default(),
        };
        // The merge, undone, done again, committed and reverted, and that
        // undone.
        // (A review's: the merge and its undoing, the rest is the same.)
        let steps = [
            ("merged", None),
            ("undone", Some(Op::Undo)),
            ("done again", Some(Op::Redo)),
            ("reverted", Some(revert)),
            ("the revert undone", Some(Op::Undo)),
            ("the revert done again", Some(Op::Redo)),
        ];
        let some = if how == How::Merge { 6 } else { 2 };
        for (step, op) in steps.into_iter().take(some) {
            let at = format!("{at}: {step}");
            let done = match op {
                None => net.merge(&name, how),
                Some(op) => net.ask(MAIN, op),
            };
            done.unwrap_or_else(|e| panic!("{at}: {e}"));
            net.compare(&at);
            assert_eq!(left_behind(&url), 0, "{at}: references of what is gone");
            let now = packages(&net.boss, &net.server, &tiles);
            for (t, p) in &now {
                let was = &seen[t];
                if was.rev == p.rev {
                    kept += 1;
                    assert_eq!(was, p, "{at}: tile {t:?} changed and was not told");
                }
            }
            seen = now;
        }
        match net.at_large() - before {
            0 => as_edits.push(what),
            _ => large.push(what),
        }
    }
    eprintln!(
        "as edits: {as_edits:?}\nat large: {large:?} {}",
        net.stats()["at_large"]
    );
    assert!(kept > 300, "{kept} tiles kept");
    // At large: only what the index by place does not follow (a section
    // added, an alignment bent or added).
    let not_followed = [
        "a shared tower moved, a section through it added",
        "an alignment bent",
        "an alignment added",
    ];
    assert_eq!(large, [not_followed, not_followed].concat());
    assert_eq!(as_edits.len(), 2 * (count - not_followed.len()));
    drop((sets, net));
}

/// How many references the database keeps of objects the main branch has
/// no more.
fn left_behind(url: &str) -> i64 {
    let mut c = postgres::Client::connect(url, postgres::NoTls).unwrap();
    c.query_one(
        "SELECT count(*) FROM object_ref r WHERE r.branch = 'main' AND NOT EXISTS (
             SELECT 1 FROM object o WHERE o.line_id = r.line_id AND o.branch = 'main'
                 AND o.kind = r.from_kind AND o.id = r.from_id AND o.gone = 0)",
        &[],
    )
    .unwrap()
    .get(0)
}

/// The rows of every table, one text each.
fn tables(url: &str) -> BTreeMap<String, String> {
    let mut c = postgres::Client::connect(url, postgres::NoTls).unwrap();
    let names: Vec<String> = c
        .query(
            "SELECT table_name FROM information_schema.tables
             WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
            &[],
        )
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    (names.into_iter())
        .map(|t| {
            let q = format!(
                "SELECT COALESCE(string_agg(x::text, chr(10) ORDER BY x::text), '') FROM \"{t}\" x"
            );
            let rows: String = c.query_one(&q, &[]).unwrap().get(0);
            (t, rows)
        })
        .collect()
}

/// A merge made to fail, and the server made to crash, after each of its
/// parts: nothing of it is in the database, the model is as it was, and the
/// same merge is made then.
#[test]
fn a_merge_stopped_between_its_parts_leaves_nothing() {
    let Some((_cluster, url)) = one_model("stopped", 240) else {
        return;
    };
    let mut net = Net::start(&url);
    let w = places(&mut net.open());
    let mut k = 0;
    for crash in [false, true] {
        for step in [Step::Uses, Step::Interest, Step::Stream, Step::Commit] {
            for whole in [false, true] {
                k += 1;
                let at = format!("{step:?}, crash: {crash}, at large: {whole}");
                let name = format!("b{k}");
                // (Something in each part: references, uses, tiles, places.)
                let mut all = edits(&net.open(), &w, k);
                let ops: Vec<Op> = all.drain(1..3).flat_map(|e| e.1).collect();
                net.branch(&name, &ops);
                net.server.probe(Probe::MergesWhole(Some(whole))).unwrap();
                let before = tables(&url);
                net.server.probe(Probe::FailAt(step, crash)).unwrap();
                let merge = ClientMsg::RequestOn {
                    id: 90_000 + k as u64,
                    model: "CH".into(),
                    op: Op::Merge {
                        other: name.clone(),
                        message: None,
                        choices: Default::default(),
                    },
                    line: MAIN.into(),
                };
                net.boss.link.send(merge).unwrap();
                let got = pump(
                    &net.boss,
                    &mut Vec::new(),
                    |m| matches!(m, ServerMsg::Response { id, .. } if *id == 90_000 + k as u64),
                );
                let Some(ServerMsg::Response { result, .. }) = got.last() else {
                    unreachable!()
                };
                let why = result.as_ref().unwrap_err();
                let said = if crash { "internal error" } else { "not kept" };
                assert!(why.contains(said), "{at}: {why}");
                let after = tables(&url);
                for (t, rows) in &before {
                    assert!(after[t] == *rows, "{at}: table {t} differs");
                }
                // (A server that crashed read all again: asked for anew.)
                net.server.probe(Probe::MergesWhole(Some(whole))).unwrap();
                net.compare(&at);
                net.merge(&name, How::Merge)
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                net.compare(&at);
                assert_ne!(tables(&url)["object"], before["object"], "{at}");
                // As before, for the next.
                net.ask(MAIN, Op::Undo).unwrap();
                net.ask(MAIN, commit("back")).unwrap();
            }
        }
    }
    drop(net);
}

/// Results asked before a merge and again after it: where they differ, the
/// first were said to be out of date. The changes: a structure of the set,
/// the tower it shares, a neighbour beyond the set, the neighbour's
/// parameters, library entries; and something far away, after which none
/// is.
#[test]
fn no_result_stays_up_to_date_whose_inputs_a_merge_changed() {
    let Some((_cluster, url)) = one_model("stale", 240) else {
        return;
    };
    let db = Network::connect(&url).unwrap();
    add_user(&db, "vera", "viewer", Scope::line("CH"));
    let mut net = Net::start(&url);
    net.ask(MAIN, wires(1.0)).unwrap();
    net.ask(MAIN, weather(10.0)).unwrap();
    net.ask(MAIN, commit("libraries")).unwrap();
    let mut s = net.open();
    let w = places(&mut s);
    let at = s.line().structure(&w.shared).unwrap().position;
    let alone = |pick: Pick| WorkingSetSpec {
        name: String::new(),
        model: "CH".into(),
        picks: vec![pick],
    };
    let route = Pick::Route {
        route: w.routes[0].clone(),
    };
    let checks: Vec<(WorkingSetSpec, ScopedCheck)> = vec![
        (
            alone(area(at, 400.0)),
            ScopedCheck::Clearances {
                case: "10 °C".into(),
                rules: RULES.into(),
            },
        ),
        (
            alone(route.clone()),
            ScopedCheck::Clearances {
                case: "10 °C".into(),
                rules: RULES.into(),
            },
        ),
        (
            alone(route.clone()),
            ScopedCheck::StructureLoads {
                structures: vec![w.shared.clone()],
            },
        ),
        (
            alone(route),
            ScopedCheck::Fields {
                case: "10 °C".into(),
                distance: None,
                amps: Some(500.0),
                limit_ut: Some(0.1),
            },
        ),
    ];
    let vera = join(&net.server, "vera");
    let mut id = 0;
    // The numbers of each check, by its question's number.
    let mut ask_all = |vera: &Joined, stale: &mut BTreeSet<u64>| -> Vec<(u64, String)> {
        (checks.iter())
            .map(|(spec, check)| {
                id += 1;
                let asked = ClientMsg::Check {
                    id,
                    working_set: Some(spec.clone()),
                    check: check.clone(),
                };
                vera.link.send(asked).unwrap();
                let got = pump_for(
                    vera,
                    &mut Vec::new(),
                    Duration::from_secs(120),
                    |m| matches!(m, ServerMsg::CheckResult { id: i, .. } if *i == id),
                );
                let mut report = None;
                for m in got {
                    match m {
                        ServerMsg::CheckStale { id, .. } => {
                            stale.insert(id);
                        }
                        ServerMsg::CheckResult { result, .. } => report = Some(result),
                        _ => {}
                    }
                }
                let mut r = *report.unwrap().unwrap_or_else(|e| panic!("{check:?}: {e}"));
                r.seconds = 0.0;
                (id, format!("{r:?}"))
            })
            .collect()
    };
    let far = (s.line().structures.iter())
        .max_by_key(|x| (x.position[0] - at[0]).hypot(x.position[1] - at[1]) as i64)
        .unwrap()
        .clone();
    let mut stale = BTreeSet::new();
    let mut was = ask_all(&vera, &mut stale);
    let mut changed: BTreeMap<String, usize> = BTreeMap::new();
    let count = edits(&s, &w, 0).len();
    for k in 0..=count {
        let s = net.open();
        let (what, ops) = if k < count {
            edits(&s, &w, k).swap_remove(k)
        } else {
            let p = far.position;
            let there = [p[0] + 0.5, p[1], p[2]];
            ("something far away", vec![moved(&far.id, there)])
        };
        // (A neighbour beyond the set moved, before one is deleted.)
        let more = (k == 0).then(|| {
            let p = s.line().structure(&w.beyond).unwrap().position;
            moved(&w.beyond, [p[0], p[1], p[2] - 4.0])
        });
        for (n, ops) in [Some(ops), more.map(|m| vec![m])]
            .into_iter()
            .flatten()
            .enumerate()
        {
            let what = if n == 0 {
                what
            } else {
                "a neighbour beyond the set moved"
            };
            // (Each on what the one before left.)
            let how = [How::Merge, How::Review][k % 2];
            let name = format!("b{k}-{n}");
            let before = net.at_large();
            stale.clear();
            net.branch(&name, &ops);
            net.merge(&name, how)
                .unwrap_or_else(|e| panic!("{what} ({how:?}): {e}"));
            let now = ask_all(&vera, &mut stale);
            let differ: Vec<u64> = (was.iter().zip(&now))
                .filter(|((_, a), (_, b))| a != b)
                .map(|((id, _), _)| *id)
                .collect();
            let said: Vec<u64> = (was.iter().map(|x| x.0))
                .filter(|i| stale.contains(i))
                .collect();
            eprintln!(
                "{what} ({how:?}): differ {differ:?}, said {said:?} of {:?}, at large {}",
                was.iter().map(|x| x.0).collect::<Vec<_>>(),
                net.at_large() - before
            );
            assert!(
                differ.iter().all(|i| stale.contains(i)),
                "{what} ({how:?}): results changed and were not said to be out of date"
            );
            if what == "something far away" {
                assert!(said.is_empty(), "{what}: {said:?}");
            }
            *changed.entry(what.to_owned()).or_default() += differ.len();
            was = now;
        }
    }
    // (The cases tell something: each of these changed a result.)
    for what in [
        "a structure moved",
        "a shared tower moved, a section through it added",
        "a neighbour beyond the set moved",
        "a route's parameters",
        "a library of wires",
        "weather cases",
    ] {
        assert!(changed[what] > 0, "{what}: {changed:?}");
    }
    drop((vera, net));
}

/// What a merge of 1, 100, … moved structures holds everybody for, by the
/// objects it changed and at large, on the synthetic country (12 000
/// pylons), for docs/development/performance.md. PostgreSQL's programs;
/// about 10 minutes.
#[test]
#[ignore = "timing on the synthetic country"]
fn what_a_merge_costs() {
    let Some((_cluster, url)) = one_model("merge-costs", 12_000) else {
        return;
    };
    let mut net = Net::start(&url);
    let ids: Vec<(String, [f64; 3])> = (net.open().line().structures.iter())
        .map(|x| (x.id.clone(), x.position))
        .collect();
    let line = net.open().line().clone();
    let all = net.open().object_keys().count();
    println!("{} structures, {all} objects", ids.len());
    let mut r = Rng(0x5eed);
    let mut k = 0;
    for n in [1, 100, 1000, 2000, 3000, 4000] {
        for whole in [false, true] {
            let (mut held, mut asked, mut reached) = (Vec::new(), Vec::new(), 0);
            for _ in 0..if n == 1 { 7 } else { 3 } {
                k += 1;
                // Side by side, as a route's are.
                let from = r.below(ids.len() - n.min(ids.len() - 1));
                let these: BTreeSet<&str> =
                    (ids[from..].iter().take(n)).map(|x| x.0.as_str()).collect();
                // (As the server counts: the objects and the sections.)
                reached = these.len()
                    + (line.sections.iter())
                        .filter(|c| (c.points.iter()).any(|p| these.contains(p.structure.as_str())))
                        .count();
                let commands: Vec<Command> = (ids[from..].iter().take(n))
                    .map(|(id, p)| Command::MoveStructure {
                        id: id.clone(),
                        position: [p[0] + 0.01 * k as f64, p[1], p[2]],
                    })
                    .collect();
                let name = format!("b{k}");
                let batch = Op::Do {
                    command: Command::Batch { commands },
                };
                net.branch(&name, &[batch]);
                net.server.probe(Probe::MergesWhole(Some(whole))).unwrap();
                let t = Instant::now();
                net.merge(&name, How::Merge).unwrap();
                asked.push(t.elapsed().as_secs_f64() * 1e3);
                let all = net.stats()["applied_ms"].clone();
                held.push(all.as_array().unwrap().last().unwrap().as_f64().unwrap());
            }
            held.sort_by(f64::total_cmp);
            asked.sort_by(f64::total_cmp);
            println!(
                "{n} moved ({reached} objects), {}: held {:.0} ms ({:.0}–{:.0}), answered {:.0} ms",
                if whole { "at large" } else { "as an edit" },
                held[held.len() / 2],
                held[0],
                held[held.len() - 1],
                asked[asked.len() / 2],
            );
        }
    }
    drop(net);
}
