// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The rights follow what they name, on a throwaway PostgreSQL cluster: a
//! pylon or a route given another id by a rename, two changing ids, an
//! undo, a merge; not kept, they are as they were.

use ohl_session::rights::{RightsData, Scope, Subject};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::rights::RightsCommand as R;

use crate::client::{Joined, NetJoin, join_network};
use crate::network::Probe;
use crate::network_tests::{
    TestNet, add_user, local, moved, net_options, structure_of, test_network, test_network_of,
    tiles_around,
};
use crate::rights_tests::{admin, assign, edit, edit_on, held, idle, pump, route_of};
use crate::server::Server;
use crate::{Op, ServerMsg, TileKey};

fn rename(kind: Kind, id: &str, to: &str) -> Command {
    Command::Rename {
        kind,
        id: id.into(),
        new_id: to.into(),
    }
}

fn run(command: Command) -> Op {
    Op::Do { command }
}

fn rights(t: &TestNet) -> RightsData {
    Network::connect(&t.url).unwrap().rights().unwrap()
}

/// The scope of assignment `id`.
fn scope(t: &TestNet, id: i64) -> Scope {
    let d = rights(t);
    let a = d.assignments.iter().find(|a| a.id == id);
    a.expect("the assignment stays").scope.clone()
}

fn join(server: &Server, user: &str, tiles: &[TileKey], log: &mut Vec<ServerMsg>) -> Joined {
    let join = NetJoin {
        tiles: held(tiles),
        ..NetJoin::default()
    };
    let j = join_network(&server.invitation_for(user), user, &join, &mut |_| {}).unwrap();
    let mut n = 0;
    if !tiles.is_empty() {
        pump(&j, log, |m| {
            n += usize::from(matches!(m, ServerMsg::Tile(_)));
            n == tiles.len()
        });
    }
    j
}

/// Closed, and the server told of it: the user may join again.
fn leave(server: &Server, j: Joined, user: &str) {
    drop(j);
    let since = std::time::Instant::now();
    while server.peers().iter().any(|p| p.user == user) {
        assert!(since.elapsed() < crate::tests::WAIT);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// No message holds `word`.
#[track_caller]
fn silent(log: &[ServerMsg], word: &str) {
    for m in log {
        let text = serde_json::to_string(m).unwrap();
        assert!(!text.contains(word), "{word} in {m:?}");
    }
}

/// A pylon hidden from a designer stays hidden and theirs not to edit,
/// whatever its id: renamed, undone, done again, two changing ids, by a
/// merge; and a rename not kept changes no right.
#[test]
fn a_deny_stays_on_its_pylon() {
    let Some(t) = test_network("renamed-pylon", 160) else {
        return;
    };
    let a = t.codes[0].clone();
    let (s1, _) = structure_of(&t, &a, 1);
    let (s2, p2) = structure_of(&t, &a, 6);
    add_user(
        &Network::connect(&t.url).unwrap(),
        "dora",
        "designer",
        Scope::line(&a),
    );
    let one = Scope {
        object: Some(s2.clone()),
        ..Scope::default()
    };
    let d = assign(&t, "user:dora", None, true, one);
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let (mut log, mut own) = (Vec::new(), Vec::new());
    let boss = join(&server, "admin", &[], &mut own);
    let tiles = tiles_around(p2, 1);
    let dora = join(&server, "dora", &tiles, &mut log);
    let mut n = 0;
    let mut ask = |log: &mut Vec<ServerMsg>, j: &Joined, line: &str, op: Op| {
        n += 1;
        edit_on(j, log, n, &a, line, op)
    };
    let object = || scope(&t, d).object.unwrap();
    // The edit refused, its answer naming nothing.
    let refused = |r: Result<String, String>, id: &str| {
        let e = r.expect_err("a hidden pylon is not edited");
        assert!(!e.contains(id), "{e}");
    };
    let shifted = [p2[0] + 0.5, p2[1], p2[2]];

    // Not kept: as it was, in the database and here.
    server.probe(Probe::FailNextCommit).unwrap();
    let name = |to: &str| run(rename(Kind::Structure, &s2, to));
    ask(&mut own, &boss, "main", name("Pylon-Q0")).unwrap_err();
    assert_eq!(object(), s2);
    refused(ask(&mut log, &dora, "main", moved(&s2, shifted)), &s2);

    ask(&mut own, &boss, "main", name("Pylon-Q1")).unwrap();
    assert_eq!(object(), "Pylon-Q1");
    refused(
        ask(&mut log, &dora, "main", moved("Pylon-Q1", shifted)),
        "Pylon-Q1",
    );
    idle(&dora, &mut log, 400);
    // Who comes later is told as little.
    leave(&server, dora, "dora");
    let dora = join(&server, "dora", &tiles, &mut log);
    idle(&dora, &mut log, 200);
    silent(&log, "Pylon-Q");
    ask(&mut own, &boss, "main", Op::Undo).unwrap();
    assert_eq!(object(), s2);
    ask(&mut own, &boss, "main", Op::Redo).unwrap();
    assert_eq!(object(), "Pylon-Q1");

    // Two pylons change ids: each keeps its rights.
    for (from, to) in [
        (s1.as_str(), "Pylon-between"),
        ("Pylon-Q1", s1.as_str()),
        ("Pylon-between", "Pylon-Q1"),
    ] {
        let turn = run(rename(Kind::Structure, from, to));
        ask(&mut own, &boss, "main", turn).unwrap();
    }
    assert_eq!(object(), s1);
    refused(ask(&mut log, &dora, "main", moved(&s1, shifted)), &s1);

    // By a branch merged.
    ask(&mut own, &boss, "main", commit("before")).unwrap();
    let made = Op::CreateLine {
        name: "other".into(),
        from: "main".into(),
    };
    ask(&mut own, &boss, "main", made).unwrap();
    let there = run(rename(Kind::Structure, &s1, "Pylon-Z9"));
    ask(&mut own, &boss, "other", there).unwrap();
    assert_eq!(object(), s1, "a branch changes no right");
    ask(&mut own, &boss, "other", commit("renamed")).unwrap();
    let merge = Op::Merge {
        other: "other".into(),
        message: None,
        choices: Default::default(),
    };
    ask(&mut own, &boss, "main", merge).unwrap();
    // (A merge does not say what was renamed: hidden under both.)
    assert_eq!(object(), s1);
    assert!(denied(&t, "dora").contains(&"Pylon-Z9".to_owned()));
    idle(&dora, &mut log, 400);
    leave(&server, dora, "dora");
    let dora = join(&server, "dora", &tiles, &mut log);
    refused(
        ask(&mut log, &dora, "main", moved("Pylon-Z9", shifted)),
        "Pylon-Z9",
    );
    idle(&dora, &mut log, 200);
    silent(&log, "Pylon-Z");
    let rows = Network::connect(&t.url).unwrap().audit_rows().unwrap();
    let followed = rows.iter().filter(|r| r[2] == "rights.followed").count();
    assert_eq!(followed, 5, "each in the audit");
    server.stop();
}

/// The objects denied `user`.
fn denied(t: &TestNet, user: &str) -> Vec<String> {
    let who = Subject::User(user.into());
    (rights(t).assignments.into_iter())
        .filter(|a| a.deny && a.subject == who)
        .filter_map(|a| a.scope.object)
        .collect()
}

/// The objects a grant names for `user`.
fn granted(t: &TestNet, user: &str) -> Vec<String> {
    let who = Subject::User(user.into());
    (rights(t).assignments.into_iter())
        .filter(|a| !a.deny && a.subject == who)
        .filter_map(|a| a.scope.object)
        .collect()
}

fn delete(kind: Kind, id: &str) -> Command {
    Command::Delete {
        kind,
        id: id.into(),
        confirm: true,
    }
}

/// Who may edit one pylon only does not bring that right onto another, nor
/// who is denied one a deny off it, by where they put what is theirs to
/// edit.
#[test]
fn nobody_moves_rights_by_moving_pylons() {
    let Some(t) = test_network("renamed-moved", 160) else {
        return;
    };
    let a = t.codes[0].clone();
    let (own, _) = structure_of(&t, &a, 3);
    let (next, _) = structure_of(&t, &a, 4);
    let (theirs, there) = structure_of(&t, &a, 8);
    let net = Network::connect(&t.url).unwrap();
    let one = |id: &str| Scope {
        object: Some(id.into()),
        ..Scope::default()
    };
    add_user(&net, "mel", "viewer", Scope::line(&a));
    assign(&t, "user:mel", Some("designer"), false, one(&own));
    // (And the alignment point it takes along.)
    let point = {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let mut tied = s.line().alignment_points.iter();
        let p = tied.find(|p| p.structure.as_ref() == Some(&own));
        p.map(|p| p.id.clone()).unwrap()
    };
    assign(&t, "user:mel", Some("designer"), false, one(&point));
    let mels = [own.clone(), point];
    add_user(&net, "dora", "designer", Scope::line(&a));
    assign(&t, "user:dora", None, true, one(&theirs));
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut log = Vec::new();
    let boss = join(&server, "admin", &[], &mut log);
    let mel = join(&server, "mel", &[], &mut log);
    let dora = join(&server, "dora", &[], &mut log);
    let mut n = 0;
    let mut ask = |j: &Joined, line: &str, op: Op| {
        n += 1;
        edit_on(j, &mut log, n, &a, line, op)
    };
    let beside = |by: f64| [there[0] + by, there[1], there[2]];

    // Theirs to edit, not to rename.
    let taken = run(rename(Kind::Structure, &own, "Pylon-M"));
    ask(&mel, "main", taken).unwrap_err();
    // Mel's pylon where another stood that was deleted; the deletion taken
    // back, by the roll-back after it and by its undo.
    let log_at = || {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        s.last_seq().unwrap()
    };
    let start = log_at();
    ask(&boss, "main", run(delete(Kind::Structure, &theirs))).unwrap();
    ask(&mel, "main", moved(&own, there)).unwrap();
    ask(&boss, "main", Op::RollbackAfter { seq: start }).unwrap();
    assert_eq!(granted(&t, "mel"), mels);
    ask(&mel, "main", moved(&theirs, beside(0.5))).unwrap_err();
    assert_eq!(denied(&t, "dora"), std::slice::from_ref(&theirs));
    ask(&dora, "main", moved(&theirs, beside(0.5))).unwrap_err();
    ask(&boss, "main", run(delete(Kind::Structure, &theirs))).unwrap();
    ask(&mel, "main", moved(&own, there)).unwrap();
    ask(&boss, "main", Op::Undo).unwrap();
    assert_eq!(granted(&t, "mel"), mels);
    ask(&mel, "main", moved(&theirs, beside(0.5))).unwrap_err();
    ask(&dora, "main", moved(&theirs, beside(0.5))).unwrap_err();

    // Dora's pylon onto the denied one's place while a branch renames that.
    ask(&boss, "main", commit("before")).unwrap();
    let made = Op::CreateLine {
        name: "other".into(),
        from: "main".into(),
    };
    ask(&boss, "main", made).unwrap();
    let hidden = run(rename(Kind::Structure, &theirs, "Pylon-H"));
    ask(&boss, "other", hidden).unwrap();
    ask(&boss, "other", commit("renamed")).unwrap();
    ask(&dora, "main", moved(&next, there)).unwrap();
    ask(&boss, "main", commit("moved")).unwrap();
    let merge = Op::Merge {
        other: "other".into(),
        message: None,
        choices: Default::default(),
    };
    ask(&boss, "main", merge).unwrap();
    assert!(denied(&t, "dora").contains(&"Pylon-H".to_owned()));
    assert!(!denied(&t, "dora").contains(&next));
    ask(&dora, "main", moved(&next, beside(9.0))).unwrap();
    ask(&dora, "main", moved("Pylon-H", beside(0.5))).unwrap_err();
    // The merge taken back: still hidden under the id it had.
    ask(&boss, "main", Op::Undo).unwrap();
    for id in [&theirs, "Pylon-H"] {
        ask(&dora, "main", moved(id, beside(0.5))).unwrap_err();
    }

    // The numbers moved on by a branch: Mel's id is the next pylon's after
    // the merge, and nothing of Mel's.
    ask(&boss, "main", commit("back")).unwrap();
    let made = Op::CreateLine {
        name: "numbers".into(),
        from: "main".into(),
    };
    ask(&boss, "main", made).unwrap();
    for (from, to) in [(own.as_str(), "Pylon-K"), (&next, own.as_str())] {
        let on = run(rename(Kind::Structure, from, to));
        ask(&boss, "numbers", on).unwrap();
    }
    ask(&boss, "numbers", commit("numbers")).unwrap();
    let merge = Op::Merge {
        other: "numbers".into(),
        message: None,
        choices: Default::default(),
    };
    ask(&boss, "main", merge).unwrap();
    assert_eq!(granted(&t, "mel"), mels[1..]);
    server.stop();
}

/// The pylons after one deleted get its number and the next ones, all in one
/// command and in steps: what is on each goes along, what was left on the
/// one deleted ends; undone and done again too. Deleted and made under another id: a deny is
/// on both.
#[test]
fn numbers_moved_down_take_their_rights_along() {
    let Some(t) = test_network("renamed-numbers", 160) else {
        return;
    };
    let a = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    let (route, u) = {
        let mut s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let route = s.line().routes[0].id.clone();
        let on = s.route_detail(&route).unwrap().structures;
        let ids: Vec<String> = on[2..7].iter().map(|x| x.id.clone()).collect();
        (route, ids)
    };
    let one = |id: &str| Scope {
        object: Some(id.into()),
        ..Scope::default()
    };
    add_user(&net, "mel", "viewer", Scope::line(&a));
    let old = assign(&t, "user:mel", Some("designer"), false, one(&u[0]));
    let role = assign(&t, "user:mel", Some("designer"), false, one(&u[1]));
    add_user(&net, "dora", "designer", Scope::line(&a));
    let deny = assign(&t, "user:dora", None, true, one(&u[2]));
    add_user(&net, "pia", "designer", Scope::line(&a));
    let part = Scope {
        route: Some(route),
        from_structure: Some(u[1].clone()),
        to_structure: Some(u[3].clone()),
        ..Scope::default()
    };
    let part = assign(&t, "user:pia", None, true, part);
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut log = Vec::new();
    let boss = join(&server, "admin", &[], &mut log);
    let dora = join(&server, "dora", &[], &mut log);
    let mut n = 0;
    let mut ask = |j: &Joined, op: Op| {
        n += 1;
        edit_on(j, &mut log, n, &a, "main", op)
    };
    let steps = || {
        let down = (1..4).map(|k| rename(Kind::Structure, &u[k], &u[k - 1]));
        std::iter::once(delete(Kind::Structure, &u[0])).chain(down)
    };
    // (role, deny, the part's ends) by the numbers they are on.
    let on = || {
        let k = |id: Option<String>| u.iter().position(|x| Some(x) == id.as_ref()).unwrap();
        let p = scope(&t, part);
        [
            k(scope(&t, role).object),
            k(scope(&t, deny).object),
            k(p.from_structure),
            k(p.to_structure),
        ]
    };
    let there = |id: i64| rights(&t).assignments.iter().any(|x| x.id == id);
    let up = |k: usize| {
        let (_, p) = {
            let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
            let x = s.line().structures.iter().find(|x| x.id == u[k]).unwrap();
            (x.id.clone(), x.position)
        };
        moved(&u[k], [p[0] + 0.1, p[1], p[2]])
    };

    let all = Command::Batch {
        commands: steps().collect(),
    };
    assert_eq!((on(), there(old)), ([1, 2, 1, 3], true));
    ask(&boss, run(all)).unwrap();
    assert_eq!((on(), there(old)), ([0, 1, 0, 2], false));
    ask(&dora, up(1)).unwrap_err();
    ask(&dora, up(2)).unwrap();
    ask(&dora, Op::Undo).unwrap();
    ask(&boss, Op::Undo).unwrap();
    assert_eq!((on(), there(old)), ([1, 2, 1, 3], false));
    ask(&dora, up(2)).unwrap_err();
    ask(&boss, Op::Redo).unwrap();
    assert_eq!((on(), there(old)), ([0, 1, 0, 2], false));
    ask(&dora, up(1)).unwrap_err();
    ask(&boss, Op::Undo).unwrap();

    for step in steps() {
        ask(&boss, run(step)).unwrap();
    }
    assert_eq!((on(), there(old)), ([0, 1, 0, 2], false));
    ask(&dora, up(1)).unwrap_err();
    ask(&dora, up(2)).unwrap();
    ask(&dora, Op::Undo).unwrap();
    for _ in 0..4 {
        ask(&boss, Op::Undo).unwrap();
    }
    assert_eq!((on(), there(old)), ([1, 2, 1, 3], false));
    ask(&dora, up(2)).unwrap_err();
    ask(&dora, up(1)).unwrap();
    ask(&dora, Op::Undo).unwrap();
    for _ in 0..4 {
        ask(&boss, Op::Redo).unwrap();
    }
    assert_eq!((on(), there(old)), ([0, 1, 0, 2], false));

    // Deleted, and made again by hand under another id, in one command.
    let again = |id: &str, to: &str| {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let x = s.line().structures.iter().find(|x| x.id == id).unwrap();
        let mut value = serde_json::to_value(x).unwrap();
        value["id"] = to.into();
        Command::Put {
            kind: Kind::Structure,
            id: to.into(),
            value,
            ord: None,
        }
    };
    let commands = vec![again(&u[1], "Pylon-N"), delete(Kind::Structure, &u[1])];
    ask(&boss, run(Command::Batch { commands })).unwrap();
    assert_eq!(denied(&t, "dora"), [u[1].clone(), "Pylon-N".to_owned()]);
    // A role lapses with its pylon, and does not come to life with a new
    // one of the id.
    let new = again(&u[4], &u[0]);
    ask(&boss, run(delete(Kind::Structure, &u[0]))).unwrap();
    assert_eq!(granted(&t, "mel"), std::slice::from_ref(&u[0]));
    ask(&boss, Op::Undo).unwrap();
    assert_eq!(granted(&t, "mel"), std::slice::from_ref(&u[0]));
    ask(&boss, Op::Redo).unwrap();
    ask(&boss, run(new)).unwrap();
    assert!(granted(&t, "mel").is_empty());
    server.stop();
}

/// A route deleted by a merge gives its rights to no other route, however
/// alike they are; its settings stay for the id only.
#[test]
fn a_deleted_route_gives_its_rights_to_none() {
    let Some(t) = test_network_of("renamed-deleted", 160, true) else {
        return;
    };
    let a = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    let line = || {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        s.line().clone()
    };
    let routes: Vec<String> = line().routes.iter().map(|r| r.id.clone()).collect();
    assert!(routes.len() > 1);
    let gone = routes[0].clone();
    add_user(&net, "mel", "viewer", Scope::line(&a));
    let whole = Scope {
        route: Some(gone.clone()),
        ..Scope::default()
    };
    let g = assign(&t, "user:mel", Some("designer"), false, whole);
    let protect = R::SetRoute {
        route: gone.clone(),
        owner_group: None,
        built: None,
        protected: Some(true),
    };
    admin(&t, protect).unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut log = Vec::new();
    let boss = join(&server, "admin", &[], &mut log);
    let mut n = 0;
    let mut ask = |on: &str, op: Op| {
        n += 1;
        edit_on(&boss, &mut log, n, &a, on, op).unwrap();
    };
    // Every route without a name, as they are made.
    for r in &routes {
        let mut v = serde_json::to_value(line().routes.iter().find(|x| x.id == *r)).unwrap();
        v["name"] = "".into();
        let put = Command::Put {
            kind: Kind::Route,
            id: r.clone(),
            value: v,
            ord: None,
        };
        ask("main", run(put));
    }
    ask("main", commit("before"));
    let made = Op::CreateLine {
        name: "other".into(),
        from: "main".into(),
    };
    ask("main", made);
    ask("other", run(delete(Kind::Route, &gone)));
    ask("other", commit("deleted"));
    let merge = Op::Merge {
        other: "other".into(),
        message: None,
        choices: Default::default(),
    };
    ask("main", merge);
    assert!(line().routes.iter().all(|r| r.id != gone));
    let now = rights(&t);
    assert_eq!(scope(&t, g).route.as_deref(), Some(gone.as_str()));
    assert_eq!(now.routes.keys().collect::<Vec<_>>(), [&gone]);
    server.stop();
}

/// Measured (not a check): what looking up a rename adds to an edit, on a
/// country of 12 000 structures with 500 rights naming pylons, parts of
/// routes and routes.
#[test]
#[ignore = "a measure, some minutes"]
fn measure_what_following_adds() {
    let Some(t) = test_network_of("renamed-measure", 12_000, true) else {
        return;
    };
    let a = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    let line = {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        s.line().clone()
    };
    add_user(&net, "mel", "viewer", Scope::line(&a));
    let ids: Vec<&String> = line.structures.iter().map(|s| &s.id).collect();
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut log = Vec::new();
    let boss = join(&server, "admin", &[], &mut log);
    let mut n = 0;
    let mut ask = |on: &str, op: Op| {
        n += 1;
        edit_on(&boss, &mut log, n, &a, on, op).unwrap();
    };
    let at = |k: usize| {
        let s = &line.structures[k * 23 % line.structures.len()];
        let p = s.position;
        moved(&s.id, [p[0] + 0.1, p[1], p[2]])
    };
    let mut seen = (0, 0);
    let mut report = |what: &str| {
        let s: serde_json::Value =
            serde_json::from_str(&server.probe(Probe::Stats).unwrap()).unwrap();
        let of = |key: &str, from: &mut usize| {
            let v = s[key].as_array().unwrap();
            let mut new: Vec<f64> = v[*from..].iter().filter_map(|x| x.as_f64()).collect();
            *from = v.len();
            new.sort_by(f64::total_cmp);
            (new[new.len() / 2], new[new.len() - 1])
        };
        let (m, x) = of("follow_us", &mut seen.0);
        let (am, ax) = of("applied_ms", &mut seen.1);
        println!("{what}: looked up {m:.1} µs (at most {x:.1}); applied {am:.1} ms ({ax:.1})");
    };
    for k in 0..50 {
        ask("main", at(k));
    }
    report("50 moves, no rights on objects");
    for k in 0..500 {
        let object = Some(ids[k * 23 % ids.len()].clone());
        let scope = Scope {
            object,
            ..Scope::default()
        };
        assign(
            &t,
            "user:mel",
            (k % 2 == 0).then_some("designer"),
            k % 2 == 1,
            scope,
        );
    }
    for k in 0..50 {
        ask("main", at(k));
    }
    report("50 moves, 500 rights on objects");
    for _ in 0..20 {
        ask("main", Op::Undo);
    }
    report("20 undos of moves");
    for k in 0..10 {
        let id = ids[k * 23 % ids.len()];
        ask(
            "main",
            run(rename(Kind::Structure, id, &format!("Pylon-N{k}"))),
        );
    }
    report("10 renames, each followed");
    for _ in 0..10 {
        ask("main", Op::Undo);
    }
    report("10 undos of them, each followed");
    // (Far enough apart that no two are on one section.)
    let commands = (0..500)
        .map(|k| {
            rename(
                Kind::Structure,
                ids[k * 23 % ids.len()],
                &format!("Pylon-R{k}"),
            )
        })
        .collect();
    ask("main", run(Command::Batch { commands }));
    report("500 renames in one command, each followed");
    ask("main", Op::Undo);
    report("their undo");
    ask("main", commit("before"));
    let made = Op::CreateLine {
        name: "other".into(),
        from: "main".into(),
    };
    ask("main", made);
    ask("other", at(100));
    ask("other", commit("moved"));
    report("(commits, a branch, an edit on it)");
    let merge = Op::Merge {
        other: "other".into(),
        message: None,
        choices: Default::default(),
    };
    ask("main", merge);
    report("a merge of one move");
    server.stop();
}

fn commit(message: &str) -> Op {
    Op::Commit {
        message: message.into(),
    }
}

/// Rights on a part of a route, and a route's protection, go on as they
/// were where an end or the route has another id.
#[test]
fn a_part_and_a_protection_stay() {
    let Some(t) = test_network("renamed-route", 160) else {
        return;
    };
    let a = t.codes[0].clone();
    let (route, from, to) = route_of(&t, &a);
    let net = Network::connect(&t.url).unwrap();
    add_user(&net, "dora", "designer", Scope::line(&a));
    add_user(&net, "gus", "designer", Scope::line(&a));
    let part = Scope {
        route: Some(route.clone()),
        from_structure: Some(from.clone()),
        to_structure: Some(to.clone()),
        ..Scope::default()
    };
    let d = assign(&t, "user:dora", None, true, part);
    let inner = {
        let mut s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let r = s.route_detail(&route).unwrap();
        r.structures[2].id.clone()
    };
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut log = Vec::new();
    let boss = join(&server, "admin", &[], &mut log);
    let gus = join(&server, "gus", &[], &mut log);
    let dora = join(&server, "dora", &[], &mut log);
    let place = |id: &str| {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let st = s.line().structures.iter().find(|x| x.id == id).unwrap();
        st.position
    };
    let p = place(&inner);
    let shift = |by: f64| moved(&inner, [p[0] + by, p[1], p[2]]);
    let mut own = Vec::new();
    edit(&dora, &mut own, 1, &a, shift(0.1)).unwrap_err();
    let end = run(rename(Kind::Structure, &from, "Pylon-E1"));
    edit(&boss, &mut log, 2, &a, end).unwrap();
    assert_eq!(scope(&t, d).from_structure.as_deref(), Some("Pylon-E1"));
    edit(&dora, &mut own, 3, &a, shift(0.2)).unwrap_err();
    // (Nobody else is held up.)
    edit(&gus, &mut log, 4, &a, shift(0.3)).unwrap();

    let protect = R::SetRoute {
        route: route.clone(),
        owner_group: None,
        built: None,
        protected: Some(true),
    };
    admin(&t, protect).unwrap();
    edit(&gus, &mut log, 5, &a, shift(0.4)).unwrap_err();
    let other = run(rename(Kind::Route, &route, "Route-W1"));
    edit(&boss, &mut log, 6, &a, other).unwrap();
    let now = rights(&t);
    assert!(now.routes["Route-W1"].protected);
    assert!(!now.routes.contains_key(&route));
    assert_eq!(scope(&t, d).route.as_deref(), Some("Route-W1"));
    edit(&gus, &mut log, 7, &a, shift(0.5)).unwrap_err();
    edit(&dora, &mut own, 8, &a, shift(0.6)).unwrap_err();
    // The assignment is still the same person's.
    let who = Subject::parse("user:dora").unwrap();
    let d = now.assignments.into_iter().find(|x| x.id == d).unwrap();
    assert!(d.deny && d.subject == who);
    server.stop();
}

/// Rights naming what main does not have are listed for who manages them,
/// a deny left without its object marked; nothing for the others.
#[test]
fn rights_naming_something_gone_are_listed() {
    let Some(t) = test_network("lapsed-rights", 160) else {
        return;
    };
    let a = t.codes[0].clone();
    let (s1, _) = structure_of(&t, &a, 1);
    let net = Network::connect(&t.url).unwrap();
    add_user(&net, "dora", "designer", Scope::line(&a));
    add_user(&net, "lena", "line_admin", Scope::line(&a));
    // Edda manages the line's rights and may not see one of its pylons.
    add_user(&net, "edda", "line_admin", Scope::line(&a));
    let (s2, _) = structure_of(&t, &a, 6);
    let route = route_of(&t, &a).0;
    // There while the rights are given, deleted after.
    let on_main = |command: &dyn Fn(&Session) -> Command| {
        let net = Network::connect_writer(&t.url).unwrap();
        let mut s = Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let command = command(&s);
        s.apply("admin", command).unwrap();
        s.commit("admin", "a tower").unwrap();
    };
    on_main(&|s| {
        let mut w = s.line().structure(&s1).unwrap().clone();
        w.id = "T-gone".into();
        w.position[0] += 20.0;
        Command::Put {
            kind: Kind::Structure,
            id: w.id.clone(),
            value: serde_json::to_value(&w).unwrap(),
            ord: None,
        }
    });
    let object = |id: &str| Scope {
        object: Some(id.into()),
        ..Scope::line(&a)
    };
    let part = Scope {
        route: Some(route.clone()),
        from_structure: Some("T-gone".into()),
        to_structure: Some(s1.clone()),
        ..Scope::line(&a)
    };
    assign(&t, "user:edda", Some("viewer"), true, object(&s2));
    let unseen = assign(&t, "user:dora", None, true, object(&s2));
    let there = assign(&t, "user:dora", None, true, object(&s1));
    let hidden = assign(&t, "user:dora", None, true, object("T-gone"));
    let role = assign(&t, "user:dora", Some("designer"), false, object("T-gone"));
    let whole = assign(&t, "user:dora", None, true, part);
    on_main(&|_| Command::Delete {
        kind: Kind::Structure,
        id: "T-gone".into(),
        confirm: true,
    });
    t._cluster.wait_for_locks_gone("net");
    let server = Server::start_network(local("lapsed-r"), net_options(&t.url)).unwrap();
    let lapsed = |who: &str| {
        let mut j = join(&server, who, &[], &mut Vec::new());
        match crate::admin_tests::ask(&mut j, crate::admin::AdminAsk::Rights) {
            Ok(crate::admin::AdminReply::Rights(v)) => v.lapsed,
            other => panic!("{other:?}"),
        }
    };
    let l = lapsed("admin");
    let of = |id: i64| l.iter().find(|x| x.assignment == Some(id));
    assert!(of(there).is_none(), "{l:?}");
    let words = |id: i64| of(id).map(|x| (x.words.as_str(), x.open)).unwrap();
    let (w, open) = words(hidden);
    assert!(
        open && w.ends_with("has no object T-gone: this deny covers nothing"),
        "{w}"
    );
    let (w, open) = words(role);
    assert!(!open && w.ends_with("this role covers nothing"), "{w}");
    let (w, open) = words(whole);
    assert!(
        !open && w.ends_with("this deny covers the whole route"),
        "{w}"
    );
    assert_eq!(l.len(), 3, "{l:?}");
    // The line's admin manages them too, and reads the same.
    assert_eq!(lapsed("lena"), l);
    // Edda reads one text for what is gone and for what is hidden from
    // them; what they see is not listed.
    let e = lapsed("edda");
    let words = |id: i64, name: &str| {
        let x = e.iter().find(|x| x.assignment == Some(id)).unwrap();
        x.words.replace(name, "X")
    };
    assert_eq!(words(hidden, "T-gone"), words(unseen, &s2));
    assert!(
        words(unseen, &s2).contains("or you may not see it"),
        "{e:?}"
    );
    assert!(e.iter().all(|x| x.assignment != Some(there)), "{e:?}");
    server.stop();
}
