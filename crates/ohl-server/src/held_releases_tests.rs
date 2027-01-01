// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A state brought back on a network leaves the routes on the library
//! releases they are pinned to, and who asked for it is told.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ohl_session::Session;
use ohl_store_pg::Network;
use ohl_store_pg::library::LibraryCommand as L;

use crate::client::{Incoming, Joined, NetJoin, join_network};
use crate::library_tests::{DRAKE, wires};
use crate::network::Probe;
use crate::network_tests::{add_user, local, moved, net_options, test_network, test_network_of};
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

/// The notices sent to `j` until now: those before the answer to a question
/// asked now (a server's heartbeats never leave a silence to wait for).
fn told_now(j: &Joined, model: &str) -> String {
    j.link
        .send(ClientMsg::RouteBranches {
            model: model.into(),
        })
        .unwrap();
    let started = Instant::now();
    let (mut told, mut others) = (String::new(), BTreeMap::<String, usize>::new());
    loop {
        assert!(
            started.elapsed() < crate::tests::WAIT,
            "no answer; came: {others:?}, notices: {told}"
        );
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::RouteBranches { .. })) => return told,
            Some(Incoming::Msg(ServerMsg::Notice { text })) => {
                told += &text;
                told.push('\n');
            }
            Some(Incoming::Msg(m)) => {
                let kind = format!("{m:?}");
                let kind = kind.split([' ', '(']).next().unwrap_or_default();
                *others.entry(kind.into()).or_default() += 1;
            }
            Some(Incoming::Closed(why)) => {
                panic!("closed: {why}; came: {others:?}, notices: {told}")
            }
            None => {}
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

/// What a state brought in says of the releases, the rows of a working set
/// and an offline file name the routes and library entries their user may
/// see; the others are counted, or not there.
#[test]
fn the_releases_are_told_to_who_may_see_them() {
    use ohl_session::revision_releases::HeldAt;
    use ohl_session::rights::{Scope, Subject};
    use ohl_session::working_set::{Pick, WorkingSetSpec};
    use ohl_store_pg::rights::RightsCommand;
    let Some(t) = test_network_of("releases-seen", 240, true) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    let a = t.codes[0].clone();
    let open = || Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let routes: Vec<String> = open().line().routes.iter().map(|r| r.id.clone()).collect();
    let (x, y) = (routes[0].clone(), routes[1].clone());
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
    // Rita sees one route; Dora all of them, but not the wires.
    let of_x = Scope {
        route: Some(x.clone()),
        ..Scope::line(&a)
    };
    add_user(&net, "rita", "designer", of_x);
    add_user(&net, "dora", "designer", Scope::line(&a));
    let deny = RightsCommand::Assign {
        subject: Subject::User("dora".into()),
        role: None,
        deny: true,
        scope: Scope {
            library_kind: Some("cables".into()),
            ..Scope::line(&a)
        },
        note: String::new(),
    };
    net.rights_command("admin", &deny).unwrap();
    let server = Server::start_network(local("abcd2359"), net_options(&t.url)).unwrap();
    let how = NetJoin::default();
    let [boss, dora] = ["admin", "dora"]
        .map(|u| join_network(&server.invitation_for(u), u, &how, &mut |_| {}).unwrap());
    let mut id = 0;
    let mut on = |j: &Joined, line: &str, op: Op| ask(j, &mut id, &a, line, op);
    let pins = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    let commit = |m: &str| Op::Commit { message: m.into() };
    on(&boss, MAIN, pins(None));
    release("P1", wires("1.120 in", "1.108 in", 0));
    on(&boss, MAIN, pins(Some(&x)));
    on(&boss, MAIN, pins(Some(&y)));
    on(&boss, MAIN, commit("pinned"));
    let shared = open().route_library_entries();
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].routes.len(), 2, "{:?}", shared[0].routes);

    // A replica, and what follows: the entry names her route alone.
    let dir = crate::tests::temp("releases-seen");
    let spec = WorkingSetSpec {
        name: String::new(),
        model: a.clone(),
        picks: vec![Pick::Route { route: x.clone() }],
    };
    let with = |file: &str| NetJoin {
        working_set: Some(spec.clone()),
        file: Some(dir.join(file)),
        ..NetJoin::default()
    };
    let part = dir.join("part.ohl");
    let rita = join_network(
        &server.invitation_for("rita"),
        "rita",
        &with("part.ohl"),
        &mut |_| {},
    )
    .unwrap();
    // (What her set leaves out, said when it opens.)
    let left_out = told_now(&rita, &a);
    assert!(left_out.contains("not shown to you"), "{left_out}");
    assert!(
        !left_out.contains(&y) && !left_out.contains("P1"),
        "{left_out}"
    );
    let of = |s: &Session| -> Vec<Vec<String>> {
        (s.route_entries_kept().into_iter())
            .map(|e| e.routes)
            .collect()
    };
    let only_x = vec![vec![x.clone()]];
    let mut copy = Session::open(&part).unwrap();
    assert_eq!(of(&copy), only_x);
    // Dora's is refused, in words that name nothing.
    drop(dora);
    let refused = join_network(
        &server.invitation_for("dora"),
        "dora",
        &with("dora.ohl"),
        &mut |_| {},
    )
    .err()
    .expect("refused");
    let named = |text: &str| {
        ["acsr", DRAKE, "P1", "P2", "cables"]
            .iter()
            .any(|w| text.contains(w))
    };
    assert!(!named(&refused), "{refused}");
    let dora = join_network(&server.invitation_for("dora"), "dora", &how, &mut |_| {}).unwrap();

    // Exported (a part of her route that hangs on no other): the file and
    // the list of its revision.
    let parts: Vec<Pick> = {
        let mut s = open();
        let ends: Vec<(String, String, String)> = (s.line().sections.iter())
            .filter_map(|w| {
                let (from, to) = (w.points.first()?, w.points.last()?);
                Some((w.id.clone(), from.structure.clone(), to.structure.clone()))
            })
            .collect();
        let keys: Vec<_> = (ends.iter())
            .map(|w| (ohl_session::Kind::Section, w.0.clone()))
            .collect();
        let of = s.object_routes(&keys);
        (ends.into_iter().zip(of))
            .filter(|(_, r)| r.len() == 1 && r.contains(&x))
            .map(|((_, from, to), _)| Pick::Structures {
                route: x.clone(),
                from,
                to,
            })
            .collect()
    };
    let out = dir.join("offline.ohl");
    let mut whys = Vec::new();
    for (n, pick) in parts.into_iter().enumerate().take(20) {
        let spec = WorkingSetSpec {
            picks: vec![pick],
            ..spec.clone()
        };
        let id = 7000 + n as u64;
        match crate::offline_tests::export_via(&rita, &mut Vec::new(), id, &spec, &out) {
            Ok(_) => break,
            Err(why) => whys.push(why),
        }
    }
    assert!(out.exists(), "{whys:?}");
    let file = Session::open_read_only(&out).unwrap();
    let head = file.head_revision().unwrap().unwrap();
    let held = file.releases_held(HeldAt::Revision(&head)).unwrap();
    assert!(!held.now && of(&file) == only_x);
    assert_eq!(held.entries[0].routes, only_x[0]);

    // Branches of both, then other releases and a pylon moved on main.
    for (who, name) in [(&rita, "of-rita"), (&boss, "of-boss")] {
        let make = Op::CreateRouteBranch {
            name: name.into(),
            routes: vec![x.clone()],
            from: MAIN.into(),
            description: String::new(),
        };
        on(who, MAIN, make);
    }
    // (Who is denied a library kind works on no branch over routes, but on
    // one over a working set.)
    let make = Op::CreateWorkingSetBranch {
        name: "of-dora".into(),
        from: MAIN.into(),
        routes: vec![x.clone()],
        team: Vec::new(),
    };
    on(&dora, MAIN, make);
    release("P2", wires("1.130 in", "1.108 in", 0));
    // The other route's alone: nothing of it comes to Rita.
    on(&boss, MAIN, pins(Some(&y)));
    let mut follow = |until: &dyn Fn(&Session) -> bool| {
        let started = Instant::now();
        let mut names = String::new();
        while !until(&copy) {
            assert!(
                started.elapsed() < crate::tests::WAIT,
                "not there: {:?}",
                of(&copy)
            );
            if let Some(Incoming::Msg(ServerMsg::Rows(r))) =
                rita.link.recv_timeout(Duration::from_millis(20))
            {
                names += &serde_json::to_string(&r).unwrap();
                crate::client::take_rows(&mut copy, "rita", &r).unwrap();
            }
        }
        names
    };
    on(&boss, MAIN, pins(Some(&x)));
    let version = |s: &Session| {
        (s.route_entries_kept().first()).map(|e| (e.version.clone(), e.routes.clone()))
    };
    let new = open().route_library_entries()[0].version.clone();
    let came = follow(&|s| version(s) == Some((new.clone(), only_x[0].clone())));
    assert!(!came.contains(&format!("\"{y}\"")), "{came}");
    let moved_on_x = {
        let mut s = open();
        let of_x = s.route_detail(&x).unwrap().structures;
        let p = s.line().structure(&of_x[1].id).unwrap().position;
        moved(&of_x[1].id, [p[0] + 0.5, p[1], p[2]])
    };
    on(&boss, MAIN, moved_on_x);
    on(&boss, MAIN, commit("other releases"));

    let mut bring = |who: &Joined, name: &str| {
        let op = Op::BringInRouteBranch {
            name: name.into(),
            choices: Default::default(),
        };
        on(who, name, op).1.join("\n")
    };
    // Who sees all is told all.
    let all = bring(&boss, "of-boss");
    for w in [&x[..], &y, DRAKE, "acsr.ohlw", "release P2"] {
        assert!(all.contains(w), "{w}: {all}");
    }
    assert!(!all.contains("not shown to you"), "{all}");
    // Rita of her route, the other counted.
    let hers = bring(&rita, "of-rita");
    for w in [
        &x[..],
        DRAKE,
        "acsr.ohlw",
        "release P2",
        "1 more, not shown to you",
    ] {
        assert!(hers.contains(w), "{w}: {hers}");
    }
    assert!(!hers.contains(&format!("oute {y}")), "{hers}");
    // Dora: both counted, no file, entry, version or release.
    let from = Op::BringIn {
        from: MAIN.into(),
        choices: Default::default(),
    };
    let none = on(&dora, "of-dora", from).1.join("\n");
    assert!(none.contains("2 more, not shown to you"), "{none}");
    assert!(!named(&none), "{none}");
    server.probe(Probe::Compare(a.clone())).unwrap();
    drop((boss, rita, dora));
    server.stop();
    drop(t);
}

/// Of sections of a line, and of the wires at them, under every parameter
/// set they take: the largest force and swings of each string, and the
/// smallest distance between each two wires; in still air and in wind.
#[derive(Debug, Default, PartialEq)]
struct Read {
    strings: BTreeMap<String, [f64; 3]>,
    wires: BTreeMap<String, f64>,
}

/// [`Read`] of `sections`, as project file `s` has them.
fn read(s: &mut Session, sections: &[String], work: &std::path::Path) -> Read {
    use ohl_clearance::{CaseTargets, Outcome};
    let files = crate::packager::LibFiles {
        files: [(
            "cables".to_owned(),
            s.engine_library_files("cables").unwrap(),
        )]
        .into(),
    };
    let caches = crate::packager::Caches::new(1, 1);
    let libs = crate::packager::model_libs("A", false, 0, files.into(), &caches, work);
    let near = ohl_session::interest::SOLVE_NEAR;
    let part = s.drawing_part(&[], sections, &[], near);
    let mut lines = vec![part.clone()];
    lines.extend(
        (ohl_clearance::parameter_sets::again(&part).iter())
            .map(|a| part.with_parameters(&a.parameters)),
    );
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"wires\"\ntarget = \"same_line\"\nradial = \"25 m\"\n",
    )
    .unwrap()
    .rules;
    let mut cases = ohl_scope::default_cases().unwrap().weather;
    cases.retain(|c| ["10 °C", "10 °C + 300 Pa wind"].contains(&c.name.as_str()));
    assert_eq!(cases.len(), 2);
    let mut out = Read::default();
    for (line, case) in (lines.iter()).flat_map(|l| cases.iter().map(move |c| (l, c))) {
        let budget = ohl_scope::solve_budget();
        let shapes: Vec<_> = ohl_line::solve::solve_line_with(line, &libs.cables, case, &budget)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        let ours = |id: &str| sections.iter().any(|s| s == id);
        for x in shapes.iter().filter(|x| ours(&x.section)) {
            for (k, held) in x.strings.iter().enumerate() {
                for st in held {
                    let of = format!("{} {k} {} {}", x.section, st.label, case.name);
                    let worst = out.strings.entry(of).or_default();
                    let now = [st.force, st.swing.across_deg, st.swing.along_deg];
                    for (w, n) in worst.iter_mut().zip(now) {
                        *w = w.max(n.abs());
                    }
                }
            }
        }
        let jumpers: Vec<_> =
            ohl_loads::jumper_sets::solve_jumpers(line, &libs.cables, case, &shapes)
                .into_iter()
                .collect::<Result<_, _>>()
                .unwrap();
        let wires = ohl_clearance::wires_of(line, &shapes, &jumpers);
        let targets = CaseTargets {
            voltages: &ohl_clearance::voltages_of(line).unwrap(),
            other_voltages: &[],
            ground: None,
            surfaces: &[],
            point_classes: &[],
            points: None,
            other_wires: &[],
            min_reach: 0.0,
        };
        for c in ohl_clearance::check_case(&rules, &case.name, &wires, targets).unwrap() {
            let Outcome::Pairs(pairs) = &c.outcome else {
                panic!("{:?}", c.outcome);
            };
            for p in pairs {
                let (a, b) = (&c.wires[p.a], &c.wires[p.b]);
                let (Some(hit), true) = (p.result.radial, ours(&a.section) && ours(&b.section))
                else {
                    continue;
                };
                let of = format!(
                    "{} {} {} {} {}",
                    a.section, a.span, b.section, b.span, case.name
                );
                let least = out.wires.entry(of).or_insert(f64::INFINITY);
                *least = least.min(hit.distance);
            }
        }
    }
    out
}

/// **A user's results beside a route with a wire of its own** (2027-01-01):
/// the entries of the routes' releases name in their copy the routes they
/// see alone, and that changes none of its strings' forces and swings nor
/// its wires' distances. A copy holding the neighbour's route (its
/// perimeter, or the route picked as well) has the whole line's results; one
/// without it says that wires are read without that route's releases.
#[test]
fn a_limited_users_results_beside_a_route_with_its_own_wire() {
    use ohl_session::rights::Scope;
    use ohl_session::working_set::{Pick, Rows, WorkingSetSpec};
    let Some(t) = test_network_of("beside", 240, true) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    let a = t.codes[0].clone();
    let open = || Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let routes: Vec<String> = open().line().routes.iter().map(|r| r.id.clone()).collect();
    let [x, y, z] = &routes[..] else {
        panic!("{routes:?}");
    };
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
        net.library_command("admin", &L::Release { kind, tag, notes })
            .unwrap();
    };
    let server = Server::start_network(local("abcd2360"), net_options(&t.url)).unwrap();
    let how = NetJoin::default();
    let boss = join_network(&server.invitation_for("admin"), "admin", &how, &mut |_| {}).unwrap();
    let mut id = 0;
    let mut pin = |route: Option<&str>| {
        let op = Op::UpdateLibraryPins {
            kinds: vec!["cables".into()],
            release: None,
            route: route.map(str::to_owned),
        };
        ask(&boss, &mut id, &a, MAIN, op);
    };
    // Two routes on one release, the neighbour's on a heavier wire.
    release("P0", wires("1.108 in", "1.108 in", 0));
    pin(None);
    release("P1", wires("1.120 in", "1.108 in", 0));
    pin(Some(x));
    pin(Some(z));
    let heavy = wires("1.130 in", "1.108 in", 0).replace("1.094 lbm/ft", "1.6 lbm/ft");
    release("P2", heavy);
    pin(Some(y));
    drop(boss);

    // The sections on towers of the two routes alone.
    let shared: Vec<String> = {
        let mut s = open();
        let keys: Vec<_> = (s.line().sections.iter())
            .map(|w| (ohl_session::Kind::Section, w.id.clone()))
            .collect();
        let on = s.object_routes(&keys);
        let both: std::collections::BTreeSet<String> = [x.clone(), y.clone()].into();
        (keys.into_iter().zip(on))
            .filter(|(_, r)| *r == both)
            .map(|((_, id), _)| id)
            .collect()
    };
    // Vera sees both routes, Rita one.
    let of = |route: &String| Scope {
        route: Some(route.clone()),
        ..Scope::line(&a)
    };
    add_user(&net, "rita", "designer", of(x));
    add_user(&net, "vera", "designer", of(x));
    let more = ohl_store_pg::rights::RightsCommand::Assign {
        subject: ohl_session::rights::Subject::User("vera".into()),
        role: Some("designer".into()),
        deny: false,
        scope: of(y),
        note: String::new(),
    };
    net.rights_command("admin", &more).unwrap();
    let whole = {
        let mut s = open();
        let entries: Vec<_> = (s.route_library_entries().iter())
            .map(|e| (ohl_session::Kind::Library, e.id()))
            .collect();
        // (The heavier release changes two wires of the file.)
        assert_eq!(entries.len(), 3);
        s.look().rows_of(&entries)
    };
    let dir = crate::tests::temp("beside");
    // What a user's copy gives, what it gives with the entries as the line
    // holds them, and what the user is told.
    let of_user = |who: &str, picked: &[&String]| -> (Vec<String>, Read, String) {
        let file = dir.join(format!("{who}-{}.ohl", picked.len()));
        let how = NetJoin {
            working_set: Some(WorkingSetSpec {
                name: String::new(),
                model: a.clone(),
                picks: (picked.iter())
                    .map(|r| Pick::Route {
                        route: (*r).clone(),
                    })
                    .collect(),
            }),
            file: Some(file.clone()),
            ..NetJoin::default()
        };
        let j = join_network(&server.invitation_for(who), who, &how, &mut |_| {}).unwrap();
        let told = told_now(&j, &a);
        let mut s = Session::open(&file).unwrap();
        let has: std::collections::BTreeSet<&str> =
            s.line().sections.iter().map(|w| w.id.as_str()).collect();
        let here: Vec<String> = (shared.iter())
            .filter(|id| has.contains(id.as_str()))
            .cloned()
            .collect();
        let mut named: Vec<String> = (s.route_entries_kept().iter())
            .flat_map(|e| e.routes.clone())
            .collect();
        named.sort();
        named.dedup();
        let filtered = read(&mut s, &here, &dir);
        let rows = Rows {
            puts: whole.clone(),
            ..Rows::default()
        };
        let changed = s.take_rows(who, rows).unwrap().is_some();
        assert_eq!(changed, who != "admin", "{who}");
        let kept: Vec<_> = (s.route_entries_kept().iter())
            .map(|e| (e.id(), e.routes.clone()))
            .collect();
        assert_eq!(kept.len(), 3, "{who}: {kept:?}");
        assert!(read(&mut s, &here, &dir) == filtered, "{who}: changed");
        eprintln!(
            "{who}, {} routes: {} of {} sections, {} strings, {} pairs of wires; entries of {named:?}; told: {told}",
            picked.len(),
            here.len(),
            shared.len(),
            filtered.strings.len(),
            filtered.wires.len(),
        );
        (named, filtered, told)
    };
    let whole_line = read(&mut open(), &shared, &dir);
    assert!(whole_line.strings.len() > 20 && whole_line.wires.len() > 20);
    let all = of_user("admin", &[x]);
    let seen = of_user("vera", &[x]);
    let both = of_user("vera", &[x, y]);
    let hidden = of_user("rita", &[x]);
    assert_eq!(all.0, routes);
    assert_eq!(seen.0, routes[..2]);
    assert_eq!(hidden.0, routes[..1]);
    // The neighbour's route in the copy: nothing differs, nothing is said.
    let note = "also on routes not in your working set";
    for (who, of) in [("admin", &all), ("both", &both)] {
        assert!(of.1 == whole_line, "{who}");
        assert!(!of.2.contains(note), "{who}: {}", of.2);
    }
    // Not in it, hidden or not picked where the perimeter is left out: its
    // heavier wire is not read, and that is said.
    for (who, of) in [("vera", &seen), ("rita", &hidden)] {
        let less = (of.1.strings.iter())
            .filter(|(k, v)| whole_line.strings[*k][0] > v[0] * 1.01)
            .count();
        let farther = (of.1.wires.iter())
            .filter(|(k, v)| (whole_line.wires.get(*k)).is_some_and(|w| *w < **v - 0.01))
            .count();
        let most = (of.1.wires.iter())
            .filter_map(|(k, v)| Some(v - whole_line.wires.get(k)?))
            .fold(0.0, f64::max);
        eprintln!(
            "{who} without the neighbour's wire: {less} strings pulled less, {farther} pairs \
             farther by more than 1 cm, {most:.3} m at most"
        );
        assert!(less > 0, "the neighbour's wire changes nothing here");
        assert!(of.2.contains(note), "{who}: {}", of.2);
    }
    let names_none = |told: &str| {
        for hidden_name in [y.as_str(), z, "P2", "P3", "acsr", DRAKE] {
            assert!(!told.contains(hidden_name), "{told}");
        }
    };
    names_none(&hidden.2);

    // While she is connected the number told is kept true: an ordinary edit
    // says nothing, every route on one release that there is none any more,
    // the neighbour's next one how many again; and a tower put on both routes
    // is one more.
    let how = NetJoin {
        working_set: Some(WorkingSetSpec {
            name: String::new(),
            model: a.clone(),
            picks: vec![Pick::Route { route: x.clone() }],
        }),
        file: Some(dir.join("rita-stays.ohl")),
        ..NetJoin::default()
    };
    let rita = join_network(&server.invitation_for("rita"), "rita", &how, &mut |_| {}).unwrap();
    let count = |told: &str| -> Option<usize> {
        let line = told.lines().find(|l| l.contains(crate::ON_OTHER_ROUTES))?;
        line.split(' ').find_map(|w| w.parse().ok())
    };
    let first = count(&told_now(&rita, &a)).expect("told");
    let boss = join_network(
        &server.invitation_for("admin"),
        "admin",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let mut id = 0;
    let mut by_boss = |op: Op| ask(&boss, &mut id, &a, MAIN, op);
    let pins = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    let alone = {
        let mut s = open();
        let keys: Vec<_> = (s.line().structures.iter())
            .map(|w| (ohl_session::Kind::Structure, w.id.clone()))
            .collect();
        let on = s.object_routes(&keys);
        let at = on.iter().position(|r| r.iter().eq([x])).expect("a tower");
        s.line().structure(&keys[at].1).expect("there").clone()
    };
    let mut p = alone.position;
    p[2] += 0.1;
    by_boss(moved(&alone.id, p));
    assert_eq!(told_now(&rita, &a), "");
    for route in [None, Some(x), Some(y), Some(z)] {
        by_boss(pins(route.map(String::as_str)));
    }
    let told = told_now(&rita, &a);
    assert!(
        told.trim_end().ends_with(crate::ON_NO_OTHER_ROUTE),
        "{told}"
    );
    names_none(&told);
    let heavier = wires("1.130 in", "1.108 in", 0).replace("1.094 lbm/ft", "1.7 lbm/ft");
    release("P3", heavier);
    by_boss(pins(Some(y)));
    let told = told_now(&rita, &a);
    assert_eq!(count(&told), Some(first), "{told}");
    names_none(&told);
    // A tower naming no route, where the one route runs; then where both do.
    let shared_at = {
        let mut s = open();
        let keys: Vec<_> = (s.line().structures.iter())
            .map(|w| (ohl_session::Kind::Structure, w.id.clone()))
            .collect();
        let on = s.object_routes(&keys);
        let at = on.iter().position(|r| r.iter().eq([x, y]));
        let id = &keys[at.expect("a tower of both")].1;
        s.line().structure(id).expect("there").position
    };
    let mut more = alone;
    (more.id, more.routes) = ("more".into(), Vec::new());
    for (at, n) in [(p, None), (shared_at, Some(first + 1))] {
        more.position = at;
        by_boss(Op::Do {
            command: ohl_session::Command::Put {
                kind: ohl_session::Kind::Structure,
                id: more.id.clone(),
                value: serde_json::to_value(&more).unwrap(),
                ord: None,
            },
        });
        let told = told_now(&rita, &a);
        assert_eq!(count(&told), n, "{told}");
        names_none(&told);
    }
    server.stop();
    drop(t);
}
