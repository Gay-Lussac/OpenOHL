// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Country libraries on a network's server (phase 9), on a throwaway
//! PostgreSQL cluster: Update library pins planned and carried out by the
//! server (its carried-out form never a client's), a locked kind refused
//! in a line, a pending draft used only in its requester's branch and
//! blocking its review and merge until granted, a withdrawn entry kept by
//! who uses it but never newly used, the use index kept with each
//! command, a built line moved only by whoever reviews it — and the
//! libraries read again while the server runs.

use std::time::{Duration, Instant};

use ohl_session::rights::Scope;
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::library::LibraryCommand as L;

use crate::client::{Incoming, Joined, NetJoin, join_network};
use crate::network_tests::{add_user, local, moved, net_options, test_network};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

pub(crate) const DRAKE: &str = "acsr-drake-26-7";

/// The shipped wire file with a second wire (a copy of the first).
fn cables() -> String {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/cables/acsr-examples.ohlw"),
    )
    .unwrap();
    let at = text.find("[[cable]]").unwrap();
    format!("{text}\n{}", text[at..].replace(DRAKE, "spare-wire"))
}

fn ask(j: &Joined, id: u64, model: &str, line: &str, op: Op) -> Result<String, String> {
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: model.into(),
            op,
            line: line.into(),
        })
        .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < crate::tests::WAIT, "no answer");
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::Response { id: i, result })) if i == id => {
                return result;
            }
            Some(Incoming::Closed(why)) => return Err(format!("closed: {why}")),
            _ => {}
        }
    }
}

fn lib(net: &Network, who: &str, c: L) -> Result<String, String> {
    net.library_command(who, &c)
        .map(|d| d.text)
        .map_err(|e| e.to_string())
}

#[test]
fn country_libraries_on_the_server() {
    let Some(t) = test_network("library", 120) else {
        return;
    };
    let a = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    // A maintainer of the wires; dora designs line A only.
    add_user(
        &net,
        "mia",
        "library_maintainer",
        Scope {
            library_kind: Some("cables".into()),
            ..Scope::default()
        },
    );
    add_user(&net, "dora", "designer", Scope::line(&a));
    lib(
        &net,
        "admin",
        L::PutFile {
            kind: "cables".into(),
            file: "acsr.ohlw".into(),
            text: cables(),
            emergency: false,
        },
    )
    .unwrap();
    lib(
        &net,
        "mia",
        L::Release {
            kind: "cables".into(),
            tag: "R1".into(),
            notes: String::new(),
        },
    )
    .unwrap();
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let join = |who: &str| {
        join_network(
            &server.invitation_for(who),
            who,
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap()
    };
    let bob = join("bob");
    let carol = join("carol");
    let dora = join("dora");

    // Update library pins, planned by the server; the carried-out form
    // is never a client's.
    let e = ask(
        &bob,
        1,
        &a,
        "main",
        Op::LibraryPins {
            pins: [("cables".to_owned(), "R1".to_owned())].into(),
            changes: vec![("cables".into(), "evil.ohlw".into(), Some("x = 1".into()))],
            stale: Default::default(),
            note: String::new(),
            route: None,
            entries: Vec::new(),
        },
    )
    .unwrap_err();
    assert!(e.contains("Update library pins"), "{e}");
    ask(
        &bob,
        2,
        &a,
        "main",
        Op::UpdateLibraryPins {
            kinds: Vec::new(),
            release: None,
            route: None,
        },
    )
    .unwrap();
    let status = net
        .library_status(
            &net.rights()
                .unwrap()
                .compile("admin", &ohl_session::rights::NoModels),
            Some(&a),
        )
        .unwrap();
    assert_eq!(status[0].kinds[0].pinned.as_deref(), Some("R1"));
    let e = ask(
        &bob,
        3,
        &a,
        "main",
        Op::UpdateLibraryPins {
            kinds: Vec::new(),
            release: None,
            route: None,
        },
    )
    .unwrap_err();
    assert!(e.contains("nothing to update"), "{e}");

    // Locked while the server runs: a line's file of the kind refused.
    lib(
        &net,
        "mia",
        L::Lock {
            kind: "cables".into(),
            file: None,
            locked: true,
            note: String::new(),
        },
    )
    .unwrap();
    let e = ask(
        &bob,
        4,
        &a,
        "main",
        Op::PutLibrary {
            kind: "cables".into(),
            name: "mine.ohlw".into(),
            text: cables(),
        },
    )
    .unwrap_err();
    assert!(e.contains("locked"), "{e}");
    let e = ask(
        &bob,
        5,
        &a,
        "main",
        Op::Do {
            command: Command::Put {
                kind: Kind::Library,
                id: "cables/mine.ohlw".into(),
                value: serde_json::json!({"id": "cables/mine.ohlw", "kind": "cables",
                    "name": "mine.ohlw", "text": "x = 1"}),
                ord: None,
            },
        },
    )
    .unwrap_err();
    assert!(e.contains("locked"), "{e}");

    // A pending draft in dora's own branch: hers only; it blocks the
    // branch's review and merge until granted.
    ask(
        &dora,
        6,
        &a,
        "main",
        Op::CreateBranch {
            name: "d1".into(),
            at: None,
        },
    )
    .unwrap();
    let new_wire = "format = \"ohl-wire\"\n[[cable]]\nid = \"new-wire\"\nname = \"N\"\n";
    let id = net
        .library_command(
            "dora",
            &L::Request {
                kind: "cables".into(),
                file: "acsr.ohlw".into(),
                text: new_wire.into(),
                entry: None,
                reason: "a new wire".into(),
                line: Some(a.clone()),
                branch: Some("d1".into()),
                routes: Vec::new(),
                draft: false,
            },
        )
        .unwrap()
        .request
        .unwrap();
    let draft = format!("request-{id}.ohlw");
    let text = net.library_state().unwrap().requests[&id].text.clone();
    let put = |j: &Joined, n: u64, line: &str| {
        ask(
            j,
            n,
            &a,
            line,
            Op::PutLibrary {
                kind: "cables".into(),
                name: draft.clone(),
                text: text.clone(),
            },
        )
    };
    assert!(
        put(&dora, 7, "main")
            .unwrap_err()
            .contains("blocks the merge")
    );
    put(&dora, 8, "d1").unwrap();
    ask(
        &dora,
        80,
        &a,
        "d1",
        Op::Commit {
            message: "a new wire".into(),
        },
    )
    .unwrap();
    let e = put(&carol, 9, "d1").unwrap_err();
    assert!(e.contains("requester"), "{e}");
    let e = ask(
        &dora,
        10,
        &a,
        "main",
        Op::SubmitReview {
            branch: "d1".into(),
            target: "main".into(),
            reviewers: Vec::new(),
            note: String::new(),
        },
    )
    .unwrap_err();
    assert!(e.contains("pending library drafts"), "{e}");
    let merge = |n: u64| {
        ask(
            &bob,
            n,
            &a,
            "main",
            Op::Merge {
                other: "d1".into(),
                message: None,
                choices: Default::default(),
            },
        )
    };
    assert!(merge(11).unwrap_err().contains("pending library drafts"));
    lib(
        &net,
        "mia",
        L::Grant {
            id,
            note: String::new(),
        },
    )
    .unwrap();
    // Granted: the merge passes (the server read the libraries again).
    merge(12).unwrap();
    let s = Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    assert!(
        s.library_files("cables")
            .unwrap()
            .iter()
            .any(|(n, _)| *n == draft),
        "the granted draft in main"
    );
    drop(s);

    // Withdrawn: who uses it keeps it (a move passes), nothing starts
    // using it; the use index follows the commands.
    lib(
        &net,
        "mia",
        L::WithdrawEntry {
            kind: "cables".into(),
            file: "acsr.ohlw".into(),
            entry: "spare-wire".into(),
            note: String::new(),
        },
    )
    .unwrap();
    let s = Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let st = s.line().structures[0].clone();
    let section = s.line().sections[0].id.clone();
    let mut value = s.object_value(Kind::Section, &section).unwrap().value();
    drop(s);
    ask(
        &bob,
        13,
        &a,
        "main",
        moved(
            &st.id,
            [st.position[0] + 0.3, st.position[1], st.position[2]],
        ),
    )
    .unwrap();
    value["cable"] = serde_json::Value::String("spare-wire".into());
    let put_section = |n: u64, v: serde_json::Value| {
        ask(
            &bob,
            n,
            &a,
            "main",
            Op::Do {
                command: Command::Put {
                    kind: Kind::Section,
                    id: section.clone(),
                    value: v,
                    ord: None,
                },
            },
        )
    };
    let e = put_section(14, value.clone()).unwrap_err();
    assert!(e.contains("withdrawn"), "{e}");
    let admin = net
        .rights()
        .unwrap()
        .compile("admin", &ohl_session::rights::NoModels);
    let before = net.uses(&admin, "cables", DRAKE).unwrap().len();
    lib(
        &net,
        "mia",
        L::RestoreEntry {
            kind: "cables".into(),
            file: "acsr.ohlw".into(),
            entry: "spare-wire".into(),
        },
    )
    .unwrap();
    put_section(15, value).unwrap();
    let spare = net.uses(&admin, "cables", "spare-wire").unwrap();
    assert!(spare.iter().any(|u| u.object == section), "{spare:?}");
    assert_eq!(net.uses(&admin, "cables", DRAKE).unwrap().len(), before - 1);

    // The parts a foundation names: the same, in the line's own files and in
    // the network's.
    let example = |file: &str| {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(dir.join("../../examples/foundations").join(file)).unwrap()
    };
    let pad = example("pad-on-named-micropiles.ohlfo");
    let other = pad.replace("example-concrete-25", "example-concrete-35");
    assert_ne!(pad, other);
    let put_head = |kind: &str, file: &str, text: &str| {
        let c = L::PutFile {
            kind: kind.into(),
            file: file.into(),
            text: text.into(),
            emergency: false,
        };
        lib(&net, "admin", c)
    };
    let parts = example("FoundationParts/example-parts.ohlfparts");
    put_head("foundation-parts", "parts.ohlfparts", &parts).unwrap();
    let put_pad = |n: u64, text: &str| {
        let op = Op::PutLibrary {
            kind: "foundations".into(),
            name: "pad.ohlfo".into(),
            text: text.into(),
        };
        ask(&bob, n, &a, "main", op)
    };
    put_pad(20, &pad).unwrap();
    for (entry, uses) in [
        ("example-concrete-25", "(1 use)"),
        ("example-concrete-35", "(0 uses)"),
    ] {
        let c = L::WithdrawEntry {
            kind: "foundation-parts".into(),
            file: "parts.ohlfparts".into(),
            entry: entry.into(),
            note: String::new(),
        };
        let said = lib(&net, "admin", c).unwrap();
        assert!(said.contains(uses), "{said}");
    }
    put_pad(21, &format!("{pad}# changed\n")).unwrap();
    let e = put_pad(22, &other).unwrap_err();
    assert!(
        e.contains(
            "entry example-concrete-35 of library foundation-parts is withdrawn: library \
             foundations/pad.ohlfo may not start using it"
        ),
        "{e}"
    );
    let e = put_head("foundations", "other.ohlfo", &other).unwrap_err();
    assert!(
        e.contains("example-concrete-35") && e.contains("may not start using it"),
        "{e}"
    );

    // Built: only whoever reviews the whole line moves its pins.
    lib(
        &net,
        "admin",
        L::PutFile {
            kind: "cables".into(),
            file: "acsr.ohlw".into(),
            text: cables().replace("1.108 in", "1.109 in"),
            emergency: true,
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    lib(
        &net,
        "mia",
        L::Release {
            kind: "cables".into(),
            tag: "R2".into(),
            notes: String::new(),
        },
    )
    .unwrap();
    lib(
        &net,
        "admin",
        L::SetBuilt {
            line: a.clone(),
            built: true,
        },
    )
    .unwrap();
    let pins = Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: None,
    };
    let e = ask(&dora, 16, &a, "main", pins.clone()).unwrap_err();
    assert!(e.contains("built"), "{e}");
    drop(server);
}

/// The wire file of the pins test: Drake (the line's wire) of diameter
/// `drake`, the spare wire (used by nothing) of diameter `spare`, and
/// `extra` more wires used by nothing.
pub(crate) fn wires(drake: &str, spare: &str, extra: usize) -> String {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/cables/acsr-examples.ohlw"),
    )
    .unwrap();
    let at = text.find("[[cable]]").unwrap();
    let entry = &text[at..];
    let mut out = format!("{}{}", &text[..at], entry.replace("1.108 in", drake));
    out.push_str(&format!(
        "\n{}",
        entry
            .replace(DRAKE, "spare-wire")
            .replace("1.108 in", spare)
    ));
    for k in 0..extra {
        out.push_str(&format!(
            "\n{}",
            entry.replace(DRAKE, &format!("extra-{k}"))
        ));
    }
    out
}

/// O17, C3's question 20: Update library pins changing no library entry
/// in use goes in place (the model's tiles, results, exports and
/// restricted views kept; the libraries' files read again when next
/// needed), one changing an entry in use at large as before — random
/// releases (the spare wire changed, a wire added, the line's own wire
/// changed), some made to fail at their commit (put back), and after each
/// the model as the server keeps it compared with the model read again
/// (`Probe::Compare`: the objects, the line, the uses, the places).
#[test]
fn library_pins_in_place_as_the_model_read_again() {
    let Some(t) = test_network("pins-in-place", 120) else {
        return;
    };
    let a = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    let (mut drake, mut spare, mut extra) = (1108, 1108, 0usize);
    let file = |drake: u32, spare: u32, extra: usize| {
        wires(
            &format!("{}.{:03} in", drake / 1000, drake % 1000),
            &format!("{}.{:03} in", spare / 1000, spare % 1000),
            extra,
        )
    };
    let release = |tag: &str, text: String| {
        lib(
            &net,
            "admin",
            L::PutFile {
                kind: "cables".into(),
                file: "acsr.ohlw".into(),
                text,
                emergency: true,
            },
        )
        .unwrap_or_else(|e| panic!("{e}"));
        lib(
            &net,
            "admin",
            L::Release {
                kind: "cables".into(),
                tag: tag.into(),
                notes: String::new(),
            },
        )
        .unwrap_or_else(|e| panic!("{e}"));
    };
    release("P0", file(drake, spare, extra));
    let server = Server::start_network(local("abcd2352"), net_options(&t.url)).unwrap();
    let bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let pins = Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: None,
    };
    let stats = || -> serde_json::Value {
        serde_json::from_str(&server.probe(crate::network::Probe::Stats).unwrap()).unwrap()
    };
    let mut id = 1;
    ask(&bob, id, &a, "main", pins.clone()).unwrap();
    server
        .probe(crate::network::Probe::Compare(a.clone()))
        .unwrap_or_else(|e| panic!("the first pins: {e}"));
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    // The line's own wire changed since the pins last moved.
    let mut in_use_changed = false;
    let (mut in_place, mut at_large, mut not_kept) = (0, 0, 0);
    for k in 1..=16 {
        match next(4) {
            0 => {
                drake += 1;
                in_use_changed = true;
            }
            1 => spare += 1,
            _ => extra += 1,
        }
        release(&format!("P{k}"), file(drake, spare, extra));
        let fail = next(4) == 0;
        if fail {
            server.probe(crate::network::Probe::FailNextCommit).unwrap();
        }
        let libs_before = stats()["libs_rev"][&a].as_u64().unwrap();
        id += 1;
        let r = ask(&bob, id, &a, "main", pins.clone());
        server
            .probe(crate::network::Probe::Compare(a.clone()))
            .unwrap_or_else(|e| panic!("step {k} (failed: {fail}): {e}"));
        let s = stats();
        let went: Vec<bool> = serde_json::from_value(s["pins_in_place"].clone()).unwrap();
        if fail {
            assert!(
                matches!(&r, Err(e) if e.contains("not kept")),
                "step {k}: {r:?}"
            );
            let put: Vec<bool> = serde_json::from_value(s["not_kept_put_back"].clone()).unwrap();
            assert_eq!(put.last(), Some(&true), "step {k}: put back");
            not_kept += 1;
            continue;
        }
        r.unwrap_or_else(|e| panic!("step {k}: {e}"));
        assert_eq!(
            went.last(),
            Some(&!in_use_changed),
            "step {k}: in place only when no entry in use changed"
        );
        assert!(
            s["libs_rev"][&a].as_u64().unwrap() > libs_before,
            "step {k}: the libraries' files read again when next needed"
        );
        // In place: no tile of the model made stale; at large: every one.
        let tiles = s["last_change_tiles"].as_u64().unwrap();
        assert_eq!(tiles == 0, !in_use_changed, "step {k}: {tiles} tiles");
        if in_use_changed {
            at_large += 1;
        } else {
            in_place += 1;
        }
        in_use_changed = false;
    }
    eprintln!("{in_place} in place, {at_large} at large, {not_kept} not kept (put back)");
    assert!(in_place >= 3 && at_large >= 1 && not_kept >= 1);
    drop(bob);
    server.stop();
    drop(t);
}

/// O17, C3's question 16: library pins per route. A route pinned to a
/// release of its own keeps the entries that differ from the model's as
/// route entries, each **once** naming its routes (two routes pinned
/// alike share one); a route pinned to the model's release again takes
/// the model's; the model's pins moving lay the pinned routes' entries
/// over its files again; the network keeps the routes' pins; a route's
/// release changing only an entry no element uses goes in place
/// (question 20's rule). After each step the model as the server keeps
/// it is compared with the model read again.
#[test]
fn library_pins_per_route() {
    let Some(t) = test_network("pins-per-route", 160) else {
        return;
    };
    let net = Network::connect(&t.url).unwrap();
    // The model of the most routes.
    let (a, routes) = t
        .codes
        .iter()
        .map(|c| {
            let s = Session::open_on(Box::new(net.store(c).unwrap()), c).unwrap();
            let r: Vec<String> = s.line().routes.iter().map(|r| r.id.clone()).collect();
            (c.clone(), r)
        })
        .max_by_key(|(_, r)| r.len())
        .unwrap();
    let file = |drake: &str, spare: &str| wires(drake, spare, 0);
    let release = |tag: &str, text: String| {
        lib(
            &net,
            "admin",
            L::PutFile {
                kind: "cables".into(),
                file: "acsr.ohlw".into(),
                text,
                emergency: true,
            },
        )
        .unwrap_or_else(|e| panic!("{e}"));
        lib(
            &net,
            "admin",
            L::Release {
                kind: "cables".into(),
                tag: tag.into(),
                notes: String::new(),
            },
        )
        .unwrap_or_else(|e| panic!("{e}"));
    };
    release("P0", file("1.108 in", "1.108 in"));
    let server = Server::start_network(local("abcd2352"), net_options(&t.url)).unwrap();
    let bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let pins = |route: Option<&str>, release: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: release.map(str::to_owned),
        route: route.map(str::to_owned),
    };
    let stats = || -> serde_json::Value {
        serde_json::from_str(&server.probe(crate::network::Probe::Stats).unwrap()).unwrap()
    };
    let entries = || {
        Session::open_on(Box::new(net.store(&a).unwrap()), &a)
            .unwrap()
            .route_library_entries()
    };
    let compare = |step: &str| {
        server
            .probe(crate::network::Probe::Compare(a.clone()))
            .unwrap_or_else(|e| panic!("{step}: {e}"));
    };
    let mut id = 1;
    ask(&bob, id, &a, "main", pins(None, None)).unwrap();
    compare("the model's pins");
    release("P1", file("1.109 in", "1.108 in"));
    let r1 = routes[0].clone();
    // Route 1 on P1: its wire differs from the model's (P0).
    id += 1;
    ask(&bob, id, &a, "main", pins(Some(&r1), None)).unwrap_or_else(|e| panic!("{e}"));
    compare("route 1 on P1");
    let e = entries();
    assert_eq!(e.len(), 1, "{e:?}");
    assert_eq!(e[0].entry, DRAKE);
    assert_eq!(e[0].routes, vec![r1.clone()]);
    assert_eq!(
        net.route_pins(&a).unwrap()[&r1]["cables"],
        "P1",
        "the network keeps the route's pins"
    );
    let went: Vec<bool> = serde_json::from_value(stats()["pins_in_place"].clone()).unwrap();
    assert_eq!(
        went.last(),
        Some(&false),
        "the wire in use changed: at large"
    );
    let line = Session::open_on(Box::new(net.store(&a).unwrap()), &a)
        .unwrap()
        .export();
    assert_eq!(line.route_libraries.sets.len(), 1);
    assert_eq!(line.route_libraries.of_route(&r1), 1);
    if let Some(r2) = routes.get(1).cloned() {
        // Route 2 pinned alike: the same entry, once, naming both.
        id += 1;
        ask(&bob, id, &a, "main", pins(Some(&r2), Some("P1"))).unwrap();
        compare("route 2 on P1");
        let e = entries();
        assert_eq!(e.len(), 1, "stored once: {e:?}");
        assert_eq!(e[0].routes, vec![r1.clone(), r2.clone()]);
        // Route 1 back on the model's release: the entry names route 2.
        id += 1;
        ask(&bob, id, &a, "main", pins(Some(&r1), Some("P0"))).unwrap();
        compare("route 1 on P0");
        let e = entries();
        assert_eq!(e[0].routes, vec![r2.clone()]);
        assert!(!net.route_pins(&a).unwrap().contains_key(&r1));
        // The model's pins on P1: route 2 (P1) is the model's again — no
        // entry of its own left.
        id += 1;
        ask(&bob, id, &a, "main", pins(None, None)).unwrap();
        compare("the model on P1");
        assert!(entries().is_empty(), "{:?}", entries());
        // A release changing only the spare wire (used by nothing): route
        // 2 moves to it in place.
        release("P2", file("1.109 in", "1.111 in"));
        id += 1;
        ask(&bob, id, &a, "main", pins(Some(&r2), None)).unwrap();
        compare("route 2 on P2");
        let e = entries();
        assert_eq!(e.len(), 1, "{e:?}");
        assert_eq!(e[0].entry, "spare-wire");
        let went: Vec<bool> = serde_json::from_value(stats()["pins_in_place"].clone()).unwrap();
        assert_eq!(
            went.last(),
            Some(&true),
            "no entry in use changed: in place"
        );
    } else {
        eprintln!("no model of two routes: the steps of two routes left out");
    }
    // A kind a route may not pin.
    id += 1;
    let e = ask(
        &bob,
        id,
        &a,
        "main",
        Op::UpdateLibraryPins {
            kinds: vec!["weather".into()],
            release: None,
            route: Some(r1.clone()),
        },
    )
    .unwrap_err();
    assert!(e.contains("nothing to update"), "{e}");
    drop(bob);
    server.stop();
    drop(t);
}
