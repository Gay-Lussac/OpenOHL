// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A state brought back on a network leaves the routes on the library
//! releases they are pinned to, and who asked for it is told.

use std::time::{Duration, Instant};

use ohl_session::Session;
use ohl_store_pg::Network;
use ohl_store_pg::library::LibraryCommand as L;

use crate::client::{Incoming, Joined, NetJoin, join_network};
use crate::library_tests::{DRAKE, wires};
use crate::network::Probe;
use crate::network_tests::{local, moved, net_options, test_network, test_network_of};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

const MAIN: &str = "main";

/// The answer to `op`, and the notices told before it.
fn ask(j: &Joined, id: &mut u64, model: &str, line: &str, op: Op) -> (String, Vec<String>) {
    *id += 1;
    let what = format!("{op:?}");
    let request = ClientMsg::RequestOn {
        id: *id,
        model: model.into(),
        op,
        line: line.into(),
    };
    j.link.send(request).unwrap();
    let started = Instant::now();
    let mut told = Vec::new();
    loop {
        assert!(started.elapsed() < crate::tests::WAIT, "no answer");
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::Notice { text })) => told.push(text),
            Some(Incoming::Msg(ServerMsg::Response { id: i, result })) if i == *id => {
                return (result.unwrap_or_else(|e| panic!("{what}: {e}")), told);
            }
            Some(Incoming::Closed(why)) => panic!("closed: {why}"),
            _ => {}
        }
    }
}

/// Whether `told` says that `route` stays on P2, where what is brought in
/// had P1.
fn stays(told: &str, route: &str) -> bool {
    told.contains(&format!(
        "The library releases of their own that route {route} holds stay as they are now, not as \
         what is brought in had them"
    )) && told.contains("(release P1) to version")
        && told.contains("(release P2)")
}

#[test]
fn a_state_brought_back_leaves_the_routes_pins() {
    let Some(t) = test_network("held-releases", 120) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    let a = t.codes[0].clone();
    let open = || Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let route = open().line().routes[0].id.clone();
    let release = |tag: &str, text: String| {
        let (kind, file) = ("cables".to_owned(), "acsr.ohlw".to_owned());
        let put = L::PutFile {
            kind: kind.clone(),
            file,
            text,
            emergency: true,
        };
        net.library_command("admin", &put).unwrap();
        let (tag, notes) = (tag.to_owned(), String::new());
        let out = L::Release { kind, tag, notes };
        net.library_command("admin", &out).unwrap();
    };
    release("P0", wires("1.108 in", "1.108 in", 0));
    let server = Server::start_network(local("abcd2353"), net_options(&t.url)).unwrap();
    let how = NetJoin::default();
    let boss = join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}).unwrap();
    let mut id = 0;
    let mut on = |line: &str, op: Op| ask(&boss, &mut id, &a, line, op);
    let pins = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    let commit = |m: &str| Op::Commit { message: m.into() };
    on(MAIN, pins(None));
    release("P1", wires("1.120 in", "1.108 in", 0));
    on(MAIN, pins(Some(&route)));
    on(MAIN, commit("pinned"));

    // The sections read with a wire of the route's own, the entries of its
    // releases and its pins.
    let held = || {
        let s = open();
        let line = s.line();
        let read = line.reading_wires();
        let of_route = (line.sections.iter().zip(&read.sections))
            .filter(|(x, y)| x.id == y.id && x.cable == DRAKE && x.cable != y.cable)
            .count();
        let entries: Vec<String> = (s.route_library_entries().iter()).map(|e| e.id()).collect();
        (of_route, entries, net.route_pins(&a).unwrap())
    };
    let was = held();
    assert!(was.0 > 0 && was.1.len() == 1, "{was:?}");
    assert_eq!(was.2[&route]["cables"], "P1");
    let mut faults: Vec<String> = Vec::new();
    let mut look = |what: &str, told: &[String]| {
        let now = held();
        eprintln!("{what}: {was:?} before, {now:?} after; told: {told:?}");
        if now != was {
            faults.push(format!("{what}: {now:?}, not {was:?}"));
        }
        // (The state brought in held the same: nothing to say.)
        if told.iter().any(|t| t.contains("library releases")) {
            faults.push(format!("{what}: told ({told:?})"));
        }
        if let Err(e) = server.probe(Probe::Compare(a.clone())) {
            faults.push(format!("{what}: {e}"));
        }
    };
    let shift = |k: usize| {
        let s = open();
        let x = &s.line().structures[k];
        moved(&x.id, [x.position[0] + 0.5, x.position[1], x.position[2]])
    };

    // Reverted.
    on(MAIN, shift(1));
    on(MAIN, commit("moved"));
    let first = open().head_revision().unwrap().unwrap();
    let revert = Op::Revert {
        revision: first.clone(),
        message: None,
        choices: Default::default(),
    };
    let (_, told) = on(MAIN, revert);
    look("revert", &told);
    // (Lost: taken again, for the next to start from the same.)
    if held() != was {
        on(MAIN, pins(Some(&route)));
    }
    // Rolled back to a revision.
    on(MAIN, shift(2));
    let back = Op::RollBackLine {
        line: MAIN.into(),
        revision: first,
    };
    let (_, told) = on(MAIN, back.clone());
    look("roll back", &told);
    if held() != was {
        on(MAIN, pins(Some(&route)));
    }
    // Merged, a library file differing.
    let branch = Op::CreateLine {
        name: "alt".into(),
        from: MAIN.into(),
    };
    on(MAIN, branch);
    let text = "format = \"ohl-weather-cases\"\nversion = 1\nname = \"test\"\n\n[[case]]\n\
                name = \"10 °C\"\ntags = [\"loads\"]\ntemperature = \"10 °C\"\n";
    let file = Op::PutLibrary {
        kind: "weather".into(),
        name: "of-alt.ohlwc".into(),
        text: text.into(),
    };
    on("alt", file);
    on("alt", commit("a file more"));
    let merge = Op::Merge {
        other: "alt".into(),
        message: None,
        choices: Default::default(),
    };
    let (_, told) = on(MAIN, merge);
    look("merge", &told);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    // On another release since: that stays, and what differs is said.
    release("P2", wires("1.130 in", "1.108 in", 0));
    on(MAIN, pins(Some(&route)));
    let (_, told) = on(MAIN, back);
    assert!(told.iter().any(|t| stays(t, &route)), "{told:?}");
    assert_eq!(held().2[&route]["cables"], "P2");
    drop(boss);
    server.stop();
    drop(t);
}

/// A branch rolled back from another, and a route back without the releases
/// it held: told to who asked, the second as NOT CHECKED.
#[test]
fn a_branch_rolled_back_from_another_and_a_route_back_without_its_own_are_told() {
    let Some(t) = test_network_of("held-releases-back", 240, true) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    let a = t.codes[0].clone();
    let open = || Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    // (A route no other hangs on: it can go alone.)
    let routes: Vec<String> = open().line().routes.iter().map(|r| r.id.clone()).collect();
    let (gone, other) = (routes[0].clone(), routes[1].clone());
    let release = |tag: &str, text: String| {
        let kind = "cables".to_owned();
        let put = L::PutFile {
            kind: kind.clone(),
            file: "acsr.ohlw".into(),
            text,
            emergency: true,
        };
        net.library_command("admin", &put).unwrap();
        let (tag, notes) = (tag.to_owned(), String::new());
        let out = L::Release { kind, tag, notes };
        net.library_command("admin", &out).unwrap();
    };
    release("P0", wires("1.108 in", "1.108 in", 0));
    let server = Server::start_network(local("abcd2356"), net_options(&t.url)).unwrap();
    let how = NetJoin::default();
    let boss = join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}).unwrap();
    let mut id = 0;
    let mut on = |line: &str, op: Op| ask(&boss, &mut id, &a, line, op);
    let pins = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    let commit = |m: &str| Op::Commit { message: m.into() };
    on(MAIN, pins(None));
    release("P1", wires("1.120 in", "1.108 in", 0));
    on(MAIN, pins(Some(&gone)));
    on(MAIN, commit("pinned"));
    let pinned = open().head_revision().unwrap().unwrap();
    release("P2", wires("1.130 in", "1.108 in", 0));
    on(MAIN, pins(Some(&gone)));
    let x = open().line().structures[2].clone();
    let shift = moved(&x.id, [x.position[0] + 0.5, x.position[1], x.position[2]]);
    on(MAIN, shift);
    on(MAIN, commit("another release"));

    // Another branch rolled back, asked from main.
    let branch = Op::CreateLine {
        name: "alt".into(),
        from: MAIN.into(),
    };
    on(MAIN, branch);
    let x = open().line().structures[1].clone();
    let shift = moved(&x.id, [x.position[0] + 0.5, x.position[1], x.position[2]]);
    on("alt", shift);
    on("alt", commit("moved"));
    let back = |line: &str| Op::RollBackLine {
        line: line.into(),
        revision: pinned.clone(),
    };
    let (_, told) = on(MAIN, back("alt"));
    assert!(told.iter().any(|t| stays(t, &gone)), "{told:?}");

    // The route deleted, a new one of its id made and deleted too (its
    // releases laid aside with it), then the state with the first back.
    let delete = Op::Do {
        command: ohl_session::Command::Delete {
            kind: ohl_session::Kind::Route,
            id: gone.clone(),
            confirm: true,
        },
    };
    let value = serde_json::to_value(&open().line().routes[0]).unwrap();
    on(MAIN, delete.clone());
    on(MAIN, pins(Some(&other)));
    // (Kept for it all that time.)
    assert_eq!(net.route_pins(&a).unwrap()[&gone]["cables"], "P2");
    let typed = Op::Do {
        command: ohl_session::Command::Put {
            kind: ohl_session::Kind::Route,
            id: gone.clone(),
            value,
            ord: None,
        },
    };
    let (_, told) = on(MAIN, typed);
    let want = format!(
        "Route {gone} is a new route: the library releases of its own that a deleted route \
         {gone} had (wires P2) are not taken over"
    );
    assert!(told.contains(&want), "{told:?}");
    on(MAIN, delete);
    on(MAIN, commit("a route less"));
    let (_, told) = on(MAIN, back(MAIN));
    let want = format!(
        "NOT CHECKED: route {gone} is back without the library releases it once held (wires)"
    );
    assert!(told.iter().any(|t| t.contains(&want)), "{told:?}");
    let stale = open().stale_routes().unwrap();
    assert!(stale.contains_key(&gone), "{stale:?}");
    server.probe(Probe::Compare(a.clone())).unwrap();
    drop(boss);
    server.stop();
    drop(t);
}

/// Everything after a log entry rolled back: the files and the routes'
/// entries are those of then, the pins stay, which is said with what the
/// next update of the pins does — and it does so.
#[test]
fn everything_after_an_entry_rolled_back_says_that_the_pins_stay() {
    let Some(t) = test_network("held-releases-after", 120) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    let a = t.codes[0].clone();
    let open = || Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let route = open().line().routes[0].id.clone();
    let release = |tag: &str, text: String| {
        let kind = "cables".to_owned();
        let put = L::PutFile {
            kind: kind.clone(),
            file: "acsr.ohlw".into(),
            text,
            emergency: true,
        };
        net.library_command("admin", &put).unwrap();
        let (tag, notes) = (tag.to_owned(), String::new());
        let out = L::Release { kind, tag, notes };
        net.library_command("admin", &out).unwrap();
    };
    release("P0", wires("1.108 in", "1.108 in", 0));
    let server = Server::start_network(local("abcd2357"), net_options(&t.url)).unwrap();
    let how = NetJoin::default();
    let boss = join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}).unwrap();
    let mut id = 0;
    let mut on = |op: Op| ask(&boss, &mut id, &a, MAIN, op);
    let pins = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    on(pins(None));
    // An edit alone taken back: nothing to say of the libraries.
    let before = open().last_seq().unwrap();
    let x = open().line().structures[1].clone();
    let shift = || moved(&x.id, [x.position[0] + 0.5, x.position[1], x.position[2]]);
    on(shift());
    let (_, told) = on(Op::RollbackAfter { seq: before });
    assert!(!told.iter().any(|t| t.contains("library pins")), "{told:?}");

    let start = open().last_seq().unwrap();
    let files = open().library_files("cables").unwrap();
    release("P1", wires("1.120 in", "1.108 in", 0));
    on(pins(Some(&route)));
    release("P2", wires("1.130 in", "1.108 in", 0));
    on(pins(None));
    let entries = open().route_library_entries();
    let after = open().library_files("cables").unwrap();
    assert!(entries.len() == 1 && after != files);
    let (_, told) = on(Op::RollbackAfter { seq: start });
    let want = format!(
        "the library pins stay as they are now: the line to wires P2; route {route} to wires P1. \
         The next Update library pins puts the files of the releases in again"
    );
    assert!(told.iter().any(|t| t.contains(&want)), "{told:?}");
    assert_eq!(open().library_files("cables").unwrap(), files);
    assert!(open().route_library_entries().is_empty());
    assert_eq!(net.line_pins(&a).unwrap()["cables"], "P2");
    on(pins(None));
    assert_eq!(open().library_files("cables").unwrap(), after);
    assert_eq!(open().route_library_entries(), entries);
    server.probe(Probe::Compare(a.clone())).unwrap();
    drop(boss);
    server.stop();
    drop(t);
}

/// A route's library pins, the saved working sets and the open ones follow
/// a rename; a deleted route's pins wait for it, and no new route of its id
/// takes them.
#[test]
fn a_routes_pins_and_the_working_sets_follow_it() {
    use ohl_session::working_set::{Pick, WorkingSetSpec};
    use ohl_session::{Command, Kind};
    let Some(t) = test_network_of("routes-follow", 240, true) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    let a = t.codes[0].clone();
    let open = || Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let routes: Vec<String> = open().line().routes.iter().map(|r| r.id.clone()).collect();
    let (x, z) = (routes[0].clone(), routes[1].clone());
    let y = "R-renamed".to_owned();
    let release = |tag: &str, text: String| {
        let kind = "cables".to_owned();
        let put = L::PutFile {
            kind: kind.clone(),
            file: "acsr.ohlw".into(),
            text,
            emergency: true,
        };
        net.library_command("admin", &put).unwrap();
        let (tag, notes) = (tag.to_owned(), String::new());
        let out = L::Release { kind, tag, notes };
        net.library_command("admin", &out).unwrap();
    };
    release("P0", wires("1.108 in", "1.108 in", 0));
    let picks = |r: &str| vec![Pick::Route { route: r.into() }];
    let saved = |r: &str| WorkingSetSpec {
        name: "mine".into(),
        model: a.clone(),
        picks: picks(r),
    };
    let set = saved(&x);
    Network::connect_writer(&t.url)
        .unwrap()
        .save_working_set("admin", &set, std::slice::from_ref(&x))
        .unwrap();
    let server = Server::start_network(local("abcd2358"), net_options(&t.url)).unwrap();
    let how = NetJoin::default();
    let boss = join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}).unwrap();
    let dir = crate::tests::temp("routes-follow");
    let with = NetJoin {
        working_set: Some(set),
        file: Some(dir.join("part.ohl")),
        ..NetJoin::default()
    };
    // (Another user: each is connected once.)
    let part = join_network(&server.invitation_for("bob"), "bob", &with, &mut |_| {}).unwrap();
    let mut id = 0;
    let mut on = |op: Op| ask(&boss, &mut id, &a, MAIN, op);
    let pins = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    on(pins(None));
    release("P1", wires("1.120 in", "1.108 in", 0));
    on(pins(Some(&x)));
    let on_routes = || {
        let kept: Vec<String> = (open().route_entries_kept().into_iter())
            .flat_map(|e| e.routes)
            .collect();
        let pinned: Vec<String> = net.route_pins(&a).unwrap().into_keys().collect();
        (kept, pinned)
    };
    let of = |r: &str| (vec![r.to_owned()], vec![r.to_owned()]);
    assert_eq!(on_routes(), of(&x));
    let run = |command| Op::Do { command };
    let rename = |from: &str, to: &str| {
        run(Command::Rename {
            kind: Kind::Route,
            id: from.into(),
            new_id: to.into(),
        })
    };
    // The set the server feeds the partial copy by, from the rows it sends.
    let fed = || {
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < crate::tests::WAIT, "no set told");
            if let Some(Incoming::Msg(ServerMsg::Rows(r))) =
                part.link.recv_timeout(Duration::from_millis(20))
                && let Some(spec) = r.spec
            {
                // (Nothing of the set goes: the route's objects are its.)
                assert!(!r.rows.deletes.iter().any(|(k, _)| *k == Kind::Structure));
                return spec.picks;
            }
        }
    };
    let set_of = || net.working_sets("admin").unwrap().remove(0);

    on(rename(&x, &y));
    assert_eq!(on_routes(), of(&y));
    assert_eq!(fed(), picks(&y));
    assert_eq!(
        (set_of().spec, set_of().routes),
        (saved(&y), vec![y.clone()])
    );
    server.probe(Probe::Compare(a.clone())).unwrap();
    on(Op::Undo);
    assert_eq!(on_routes(), of(&x));
    assert_eq!(fed(), picks(&x));
    on(Op::Redo);
    assert_eq!(on_routes(), of(&y));
    on(Op::Undo);
    assert_eq!(on_routes(), of(&x));

    // Deleted: kept, not shown as lost, there again with the undo.
    let gone = || {
        run(Command::Delete {
            kind: Kind::Route,
            id: x.clone(),
            confirm: true,
        })
    };
    on(gone());
    assert_eq!(on_routes(), of(&x));
    assert!(open().route_library_entries().is_empty());
    assert!(net.pins_lost(&a, &open()).unwrap().is_empty());
    on(Op::Undo);
    assert_eq!(on_routes(), of(&x));
    // Another route renamed onto it: neither; undone, both again.
    on(gone());
    let (_, told) = on(rename(&z, &x));
    let want = format!("Route {x} is a new route: the library releases of its own");
    assert!(told.iter().any(|t| t.contains(&want)), "{told:?}");
    assert_eq!(on_routes(), (vec![], vec![]));
    on(Op::Undo);
    assert_eq!(on_routes(), of(&x));
    on(Op::Redo);
    assert_eq!(on_routes(), (vec![], vec![]));
    on(Op::Undo);
    on(Op::Undo);
    assert_eq!(on_routes(), of(&x));
    assert_eq!(open().route_library_entries().len(), 1);
    // A pins update of the line changes nothing of it.
    on(rename(&x, &y));
    on(pins(None));
    assert_eq!(on_routes().1, std::slice::from_ref(&y));
    server.probe(Probe::Compare(a.clone())).unwrap();
    drop((boss, part));
    server.stop();
    drop(t);
}
