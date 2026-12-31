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
use crate::network_tests::{local, moved, net_options, test_network};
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
        let want = format!("The library releases of their own that route {route} holds stay");
        if !told.iter().any(|t| t.contains(&want)) {
            faults.push(format!("{what}: not told ({told:?})"));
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
    let (_, told) = on(MAIN, back);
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
    drop(boss);
    server.stop();
    drop(t);
}
